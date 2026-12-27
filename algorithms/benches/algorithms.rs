//! Speed of the algorithms that other projects are most likely to use.

use algorithms::clustering::kmeans::kmeans;
use algorithms::distributed::sha256;
use algorithms::fields::diffusion::{ConjugateGradient, POISSON, Plate};
use algorithms::fields::waves::Tank;
use algorithms::images::jpeg::{ColorDetail, encode};
use algorithms::images::picture::lighthouse;
use algorithms::language::language_model::{LanguageModel, Shape, Trainer};
use algorithms::language::tokenizer::Tokenizer;
use algorithms::more_statistic::Pcg32;
use algorithms::more_statistic::pagerank::Web;
use algorithms::networks::routing::{Prefix, RoutingTable};
use algorithms::rendering::gaussian_splatting::{Camera, Renderer, Style};
use algorithms::rendering::path_tracing::{Film, Settings, cornell_box};
use algorithms::rendering::splat_scene::island;
use algorithms::simulation::cloth::Cloth;
use algorithms::simulation::flip::FlipWater;
use algorithms::simulation::stable_fluids::Fluid;
use algorithms::structures::b_plus_tree::BPlusTree;
use algorithms::structures::compression::{huffman, lz77};
use algorithms::structures::morton::{encode_2d, hilbert_encode};
use algorithms::structures::sorting::{quicksort, radix_sort};
use criterion::{BatchSize, Criterion, Throughput, criterion_group, criterion_main};
use std::hint::black_box;

fn numbers(count: usize) -> Vec<u32> {
    let mut random = Pcg32::new(1);
    (0..count).map(|_| random.next_u32()).collect()
}

fn structures(c: &mut Criterion) {
    let cells = numbers(8192);
    let mut group = c.benchmark_group("curves of 4096 cells");
    group.bench_function("morton", |b| {
        b.iter(|| {
            let (cells, _) = black_box(&cells).as_chunks();
            let codes = cells.iter().map(|&[x, y]| encode_2d(x, y));
            codes.fold(0, |sum, code| sum ^ code)
        });
    });
    group.bench_function("hilbert", |b| {
        b.iter(|| {
            let (cells, _) = black_box(&cells).as_chunks();
            let codes = cells.iter().map(|&[x, y]| hilbert_encode(x, y, 32));
            codes.fold(0, |sum, code| sum ^ code)
        });
    });
    group.finish();

    let items = numbers(65_536);
    let mut group = c.benchmark_group("sort 65536 numbers");
    let copy = || items.clone();
    group.bench_function("quicksort", |b| {
        b.iter_batched_ref(copy, |items| quicksort(items), BatchSize::LargeInput);
    });
    group.bench_function("radix sort", |b| {
        let mut buffer = Vec::new();
        b.iter_batched_ref(
            copy,
            |items| radix_sort(items, &mut buffer),
            BatchSize::LargeInput,
        );
    });
    group.bench_function("standard library", |b| {
        b.iter_batched_ref(copy, |items| items.sort_unstable(), BatchSize::LargeInput);
    });
    group.finish();

    let mut tree = BPlusTree::new(4096);
    for &key in &items {
        tree.insert(key, !key);
    }
    c.bench_function("find 65536 keys in a B+ tree", |b| {
        b.iter(|| {
            let found = black_box(&items).iter().filter_map(|&key| tree.get(key));
            found.fold(0, |sum, value| sum ^ value)
        });
    });
}

fn bytes(c: &mut Criterion) {
    let page = include_bytes!("../src/structures/b_plus_tree.rs");
    let mut group = c.benchmark_group("bytes of a source file");
    group.throughput(Throughput::Bytes(page.len() as u64));
    group.bench_function("huffman", |b| b.iter(|| huffman::encode(black_box(page))));
    group.bench_function("lz77", |b| b.iter(|| lz77::encode(black_box(page))));
    group.bench_function("sha256", |b| b.iter(|| sha256::digest(black_box(page))));
    group.finish();
}

fn networks(c: &mut Criterion) {
    let mut table = RoutingTable::new();
    let addresses = numbers(10_000);
    for (i, &address) in (0..).zip(&addresses) {
        table.insert(Prefix::containing(address, 8 + (i % 17) as u8), i);
    }
    c.bench_function("10000 lookups in 10000 routes", |b| {
        b.iter(|| {
            let hops = black_box(&addresses).iter().map(|&a| table.lookup(a));
            hops.flatten().fold(0, |sum, (_, hop)| sum ^ hop)
        });
    });

    let web = Web::random(100_000, 8, &mut Pcg32::new(1));
    let now = vec![1e-5; 100_000];
    let mut after = vec![0.0; 100_000];
    c.bench_function("one round of PageRank on 100000 pages", |b| {
        b.iter(|| web.round(0.85, black_box(&now), &mut after));
    });
}

fn fields(c: &mut Criterion) {
    let mut tank = Tank::new(400, 260, 0.8).expect("the step is short enough");
    tank.push(200, 130, 1.0);
    c.bench_function("one step of waves on 400 x 260 cells", |b| {
        b.iter(|| tank.step());
    });

    let mut plate = Plate::new(129, 129);
    let edge = |i: usize| [i % 129, i / 129].iter().any(|&place| place % 128 == 0);
    plate.fixed = (0..129 * 129).map(edge).collect();
    let source = vec![1.0; 129 * 129];
    c.bench_function("Poisson equation on 129 x 129 cells", |b| {
        b.iter(|| {
            let mut u = vec![0.0; source.len()];
            ConjugateGradient::default().solve(&plate, POISSON, &mut u, &source, 1e-6, 1000)
        });
    });
}

fn simulation(c: &mut Criterion) {
    // Each step is one frame of a film with 60 pictures per second.
    const FRAME: f32 = 1.0 / 60.0;
    let mut group = c.benchmark_group("one frame");
    let mut cloth = Cloth::sheet(50, 50, 0.02, 0.2);
    cloth.pin(0);
    cloth.self_collision = true;
    group.bench_function("cloth of 2500 particles", |b| b.iter(|| cloth.step(FRAME)));

    let mut smoke = Fluid::tunnel(200, 100, 0.01, 1.5);
    group.bench_function("smoke in 200 x 100 cells", |b| {
        b.iter(|| smoke.step(FRAME, 40));
    });

    let mut water = FlipWater::new(100, 60, 0.02);
    water.fill([0.02, 0.02], [0.8, 1.0]);
    group.bench_function("splashing water in 100 x 60 cells", |b| {
        b.iter(|| water.step(FRAME, 40));
    });
}

fn data(c: &mut Criterion) {
    let mut random = Pcg32::new(1);
    let points: Vec<f64> = (0..200_000).map(|_| random.unit()).collect();
    c.bench_function("16 groups in 100000 points with k-means", |b| {
        b.iter(|| kmeans(black_box(&points), 2, 16, &mut Pcg32::new(1)));
    });
}

fn pictures(c: &mut Criterion) {
    let photo = lighthouse(256, 192);
    c.bench_function("JPEG with 256 x 192 pixels", |b| {
        b.iter(|| encode(black_box(&photo), 256, 192, 75, ColorDetail::Quarter));
    });

    let blobs = island();
    let camera = Camera::orbit([0.0, 0.6, 0.0], 7.0, [0.5, 0.4], 1.7, [640, 320]);
    let mut renderer = Renderer::default();
    c.bench_function("Gaussian splats with 640 x 320 pixels", |b| {
        b.iter(|| renderer.draw(black_box(&blobs), &camera, Style::default()));
    });

    let (scene, camera) = cornell_box();
    let mut film = Film::new(64, 64, 1);
    let settings = Settings {
        bounces: 1000,
        ask_lamps: true,
    };
    c.bench_function("one path for each of 64 x 64 pixels", |b| {
        b.iter(|| {
            for pixel in 0..64 * 64 {
                film.sample(pixel, &scene, &camera, settings, |_| {});
            }
        });
    });
}

fn language(c: &mut Criterion) {
    let mut random = Pcg32::new(1);
    let shape = Shape {
        vocabulary: 40,
        context: 64,
        width: 48,
        heads: 4,
        blocks: 2,
    };
    let model = LanguageModel::new(shape, 1);
    let mut trainer = Trainer::new(&model);
    let piece: Vec<u32> = (0..65).map(|_| random.below(40)).collect();
    c.bench_function("one training example of the language model", |b| {
        b.iter(|| trainer.read(&model, black_box(&piece)));
    });

    let story = "the cat sat on the wall and looked at the river. ".repeat(20);
    let tokenizer = Tokenizer::train(story.as_bytes(), 512);
    let long = story.repeat(100);
    let mut group = c.benchmark_group("tokenizer");
    group.throughput(Throughput::Bytes(long.len() as u64));
    group.bench_function("encode", |b| {
        b.iter(|| tokenizer.encode(black_box(long.as_bytes())));
    });
}

criterion_group!(
    benches, structures, bytes, networks, fields, simulation, data, pictures, language
);
criterion_main!(benches);
