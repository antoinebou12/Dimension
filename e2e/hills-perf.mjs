// From the root: node e2e/hills-perf.mjs after.jsonl editor/wasm-demo idle,drive,armed,dig,max,off
// Baseline builds support idle,drive. Each trial appends one JSON line, including raw timings.
import { chromium } from 'playwright';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { appendFileSync } from 'node:fs';
import { cpus, hostname } from 'node:os';

const [output, root = 'editor/wasm-demo', modes = 'idle,drive'] = process.argv.slice(2);
if (!output) throw Error('Supply a JSONL output path');
const server = spawn(process.execPath, ['e2e/serve.mjs', root, '39471'], {stdio:['ignore','pipe','inherit']});
let browser;
try {
  await Promise.race([once(server.stdout, 'data'), once(server, 'exit').then(() => {
    throw Error('Could not start the editor server');
  })]);
  browser = await chromium.launch({ channel: 'chrome' });
  for (const mode of modes.split(',')) for (let trial = 1; trial <= 3; trial++) {
    if (!['idle','drive','armed','dig','max','off'].includes(mode)) throw Error(mode);
    const digging = ['dig','max','off'].includes(mode);
    const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
    page.on('pageerror', console.error);
    page.on('console', m => { if (m.type() === 'error') console.error(m.text()); });
    await page.goto('http://127.0.0.1:39471/?backend=webgl2&start=2d&tutorial=0');
    await page.waitForSelector('html[data-ready=true]', {timeout:90000});
    const setup = await page.evaluate(async mode => {
      const { run, state, stats } = window.DimensionStudio;
      run({type:'load_preset', name:'hill-car', space:'2d'});
      window.bytes = (await import('/js/bridge.js')).wasmBytes;
      const id = state().tree.find(n => n.name === 'Hills').id;
      if (mode === 'max') run({type:'set', id, path:'shape.size', value:[81,2.6]});
      if (mode === 'off') run({type:'timeline', enabled:false});
      if (!['idle','drive'].includes(mode)) {
        run({type:'select', ids:[id]});
        run({type:'tool', name:'sculpt'});
        run({type:'set', path:'tool.sculpt.strength', value:0.05});
      }
      if (state().playing !== (mode !== 'idle')) run({type:mode === 'idle' ? 'pause' : 'play'});
      return [state().name, state().playing, state().timeline, stats()];
    }, mode);
    console.log(mode, trial, setup[0], setup[1], setup[2].enabled);
    if (setup[1] !== (mode !== 'idle') || setup[2].enabled !== (mode !== 'off')) throw Error('Unexpected timeline');
    const path = digging && await page.evaluate(prepareStroke, mode);
    let done = false;
    const trace = page.evaluate(async () => {
      const frame = () => new Promise(requestAnimationFrame);
      const start = await frame();
      let last = start;
      while (last - start < 5000) last = await frame();
      const begin = performance.now(), before = DimensionStudio.stats(), frames = [];
      do {
        const now = await frame();
        frames.push(now - last);
        last = now;
      } while (performance.now() - begin < 30000);
      const elapsed = (performance.now()-begin)/1000, after = DimensionStudio.stats();
      return {before, after, frames, elapsed, peakBytes: bytes(), speed:(after.time-before.time)/elapsed,
        stepsPerSecond:(after.steps-before.steps)/elapsed, restarts:after.restarts-before.restarts,
        samples:window.samples?.filter(s=>s.at>=begin)};
    }).finally(() => { done = true; });
    if (digging) {
      await page.mouse.move(path.start, path.y);
      await page.keyboard.down('Control');
      await page.mouse.down();
      let step = 0;
      while (!done) {
        step = (step + 1) % 80;
        await page.mouse.move(path.start + (path.end-path.start)*(1-Math.abs(step-40)/40), path.y);
      }
      await page.mouse.up();
      await page.keyboard.up('Control');
    }
    const data = await trace;
    if (digging && !data.samples.length) throw Error('No measured sculpt commits');
    data.final = await page.evaluate(() => DimensionStudio.stats());
    if (data.samples) {
      data.editMs = percentiles(data.samples.map(s=>s.edit));
      data.responseMs = percentiles(data.samples.map(s=>s.response));
      console.log(data.editMs, data.responseMs, data.restarts);
    }
    const ms = percentiles([...data.frames]);
    console.log(ms, data.speed, data.peakBytes);
    appendFileSync(output, JSON.stringify({mode,trial,chrome:browser.version(),cpu:cpus()[0].model,device:hostname(),setup,ms,...data})+'\n');
    await page.close();
  }
} finally {
  await browser?.close();
  server.kill();
}

function percentiles(values) {
  values.sort((a,b)=>a-b);
  return [0.5,0.95,0.99].map(p=>values[Math.ceil(values.length*p)-1]);
}

// Project the flat left shoulder of the preset using the active 2D camera.
function prepareStroke(mode) {
  const { studio, stats } = window.DimensionStudio;
  const rect = document.querySelector('[data-testid="canvas"]').getBoundingClientRect();
  const [x,y] = studio.place(0,0);
  const scale = 100/(studio.place(100,0)[0]-x);
  const start = rect.left + ((mode === 'max' ? -12.5 : -7)-x)*scale;
  const end = rect.left + (10-x)*scale;
  const top = rect.top + y*scale;
  if (start >= rect.right || end <= rect.left || top <= rect.top || top >= rect.bottom)
    throw Error('Stroke outside the viewport');
  window.samples = [];
  let pending, count = stats().sculpt_commits;
  const input = e => { if (e.buttons & 1) pending ??= e.timeStamp; };
  addEventListener('pointerdown', input, true);
  addEventListener('pointermove', input, true);
  const draw = studio.draw.bind(studio);
  studio.draw = () => {
    draw();
    const at = performance.now();
    const current = stats();
    if (current.sculpt_commits > count && pending !== undefined) {
      // Draw submission is a proxy for visibility. Chrome's compositor presents later.
      window.samples.push({at, response:at-pending, edit:current.sculpt_ms, commits:current.sculpt_commits-count});
      pending = undefined;
    }
    count = current.sculpt_commits;
  };
  return {start,end,y:top};
}
