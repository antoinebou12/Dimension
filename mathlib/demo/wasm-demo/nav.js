/**
 * The bar on top of every demo page: back to all demos, a menu with the little boxes of each
 * topic, a search, and the way to the previous and the next demo.
 *
 * Topics, boxes and pictures come from the start page (website/index.html), so there is only one
 * list. The link "← All demos" in the subtitle of a page tells where that is. Without the start
 * page, for example when a demo is served alone, the bar still has that link and the theme button.
 *
 * The start page loads this file with `data-start` and uses its icons and its search.
 */
(function () {
  const start = document.currentScript.dataset.start !== undefined;
  if (!start) document.documentElement.classList.add("has-bar");

  // Drawn on a 24 × 24 grid with lines only. The topics have the names of their sections.
  const ICONS = {
    all: '<rect x="4" y="4" width="6.5" height="6.5" rx="1.5"/><rect x="13.5" y="4" width="6.5" height="6.5" rx="1.5"/><rect x="4" y="13.5" width="6.5" height="6.5" rx="1.5"/><rect x="13.5" y="13.5" width="6.5" height="6.5" rx="1.5"/>',
    collision: '<rect x="3.5" y="3.5" width="11" height="11" rx="1.5"/><circle cx="15" cy="15" r="5.5"/>',
    physics: '<circle cx="17.5" cy="6.5" r="3"/><path d="M3 20.5h18M3.5 7C6 8 7.5 13 8 20.5c.7-5 2.5-8.5 5.5-10.5"/>',
    soft: '<path d="M4 17c2-9 6-9 8-4s6 5 8-6M4 19h16"/><circle cx="12" cy="13" r="1.5"/>',
    granular: '<circle cx="7" cy="18" r="2"/><circle cx="12" cy="18" r="2"/><circle cx="17" cy="18" r="2"/><circle cx="9.5" cy="14" r="2"/><circle cx="14.5" cy="14" r="2"/><circle cx="12" cy="10" r="2"/>',
    fluids: '<path d="M12 3.2C8.5 8 6 11.4 6 14.5a6 6 0 0 0 12 0C18 11.4 15.5 8 12 3.2z"/><path d="M9.5 15.2a2.8 2.8 0 0 0 2.8 2.3"/>',
    muscles: '<path d="M5 17c2-6 5-10 9-10 3 0 5 2 5 5 0 4-4 6-14 5zM8 15c3-4 6-5 9-3"/>',
    skinning: '<circle cx="6" cy="17" r="2.2"/><circle cx="12" cy="11" r="2.2"/><circle cx="18" cy="7" r="2.2"/><path d="M7.6 15.4l2.8-2.8M13.6 9.4l2.8-0.8"/>',
    fields: '<circle cx="7" cy="12" r="2"/><circle cx="17" cy="12" r="2"/><path d="M8.7 10.2c2-1.8 4.6-1.8 6.6 0M8.7 13.8c2 1.8 4.6 1.8 6.6 0M6 9.8c1.5-7 10.5-7 12 0M6 14.2c1.5 7 10.5 7 12 0"/>',
    kinematics: '<path d="M3.5 20.5h7M7 20.5V14M8.6 10.6l5.3-4M17 7l2.2 4.5M17 13.6l2.2-2.1 2.6 1.4"/><circle cx="7" cy="12" r="2"/><circle cx="15.8" cy="5.3" r="2"/>',
    robots: '<rect x="5" y="8.5" width="14" height="10.5" rx="2.5"/><path d="M12 8.5V4.8M2.5 12v4M21.5 12v4M9.5 16h5"/><circle cx="12" cy="3.7" r="1.1"/><circle cx="9.2" cy="12.6" r="0.9"/><circle cx="14.8" cy="12.6" r="0.9"/>',
    meshes: '<path d="M12 3.5l9 16H3zM7.5 11.5h9L12 19.5z"/>',
    graphs: '<path d="M7.4 7l9.3 1.5M6.5 8.8l3.9 7.3M17.8 11l-3.6 5.3"/><circle cx="5" cy="6.5" r="2.5"/><circle cx="19" cy="8.7" r="2.5"/><circle cx="12" cy="18" r="2.5"/>',
    structures: '<rect x="9" y="3.5" width="6" height="5" rx="1.2"/><rect x="3" y="15.5" width="6" height="5" rx="1.2"/><rect x="15" y="15.5" width="6" height="5" rx="1.2"/><path d="M12 8.5V12M6 15.5V12h12v3.5"/>',
    networks: '<circle cx="12" cy="12" r="8.5"/><path d="M3.5 12h17M12 3.5c5 5 5 12 0 17M12 3.5c-5 5-5 12 0 17"/>',
    learning: '<path d="M4.5 20.5l15-17"/><circle cx="6" cy="6" r="1.5"/><circle cx="11" cy="5" r="1.5"/><circle cx="6" cy="11.5" r="1.5"/><circle cx="18" cy="12.5" r="1.5"/><circle cx="13" cy="19" r="1.5"/><circle cx="18.5" cy="18.5" r="1.5"/>',
    language: '<path d="M4 4.5h16v11.5h-9L6.5 20v-4H4zM8 8.5h8M8 12h5"/>',
    optimization: '<path d="M3 4.5c1.5 10.5 4.5 15.5 9 15.5s7.5-5 9-15.5"/><circle cx="12" cy="14.5" r="2.5"/>',
    matrices: '<path d="M7 4H4v16h3M17 4h3v16h-3M9 9h.01M15 9h.01M9 15h.01M15 15h.01"/>',
    solving: '<path d="M4 19l6.2-5M13.9 10.9L20 6M4 7l6.2 4.2M13.9 13.8L20 18"/><circle cx="12" cy="12.5" r="2.3"/>',
    numerical: '<path d="M3 20.5h18M3.5 15C7 5 12 4 20.5 8M8 20.5V8M12.5 20.5V6.2M17 20.5V6.8"/>',
    statistic: '<rect x="4" y="4" width="16" height="16" rx="3"/><path d="M8.5 8.5h.01M15.5 8.5h.01M12 12h.01M8.5 15.5h.01M15.5 15.5h.01"/>',
    signals: '<path d="M2 12c1.7-8 3.4-8 5 0s3.3 8 5 0 3.4-8 5 0 3.3 8 5 0"/>',
    images: '<rect x="3.5" y="5" width="17" height="14" rx="2"/><circle cx="8.5" cy="9.7" r="1.5"/><path d="M4 17.5l5-5 3.5 3.5 2.5-2.5 5 5"/>',
    rendering: '<circle cx="14" cy="14.5" r="6"/><path d="M3 3l4 4M3 9l3.5-.5M9 3l-.5 3.5M11 14.5a3 3 0 0 1 3-3"/>',
    offline: '<circle cx="12" cy="12" r="4"/><path d="M12 3v3M12 18v3M3 12h3M18 12h3M5.6 5.6l2.1 2.1M16.3 16.3l2.1 2.1M18.4 5.6l-2.1 2.1M7.7 16.3l-2.1 2.1"/>',
    circuits: '<rect x="7" y="7" width="10" height="10" rx="1.5"/><path d="M10 7V3.5M14 7V3.5M10 20.5V17M14 20.5V17M7 10H3.5M7 14H3.5M20.5 10H17M20.5 14H17"/>',
    scenes: '<path d="M12 3l8 4.5v9L12 21l-8-4.5v-9zM4 7.5l8 4.5 8-4.5M12 12v9"/>',
    search: '<circle cx="11" cy="11" r="6.5"/><path d="M16 16l4.5 4.5"/>',
    left: '<path d="M14.5 6l-6 6 6 6"/>',
    right: '<path d="M9.5 6l6 6-6 6"/>',
    down: '<path d="M6.5 9.5l5.5 5.5 5.5-5.5"/>',
    close: '<path d="M6 6l12 12M18 6L6 18"/>',
  };
  const icon = (name) =>
    `<svg class="icon" viewBox="0 0 24 24" aria-hidden="true">${ICONS[name] ?? ICONS.all}</svg>`;

  /** An element with text, attributes and children. `icon` puts a picture in front. */
  function make(tag, { icon: picture, text, ...attributes } = {}, ...children) {
    const node = document.createElement(tag);
    for (const [name, value] of Object.entries(attributes)) node.setAttribute(name, value);
    if (picture) node.innerHTML = icon(picture);
    if (text) node.append(text);
    node.append(...children);
    return node;
  }

  /** Boxes that contain every word that was typed. Those with all words in the name come first. */
  function search(boxes, words) {
    const all = words.toLowerCase().split(/\s+/);
    const has = (text) => all.every((word) => text.toLowerCase().includes(word));
    return boxes
      .filter((box) => has(`${box.name} ${box.about} ${box.topic.name}`))
      .sort((a, b) => has(b.name) - has(a.name));
  }

  /** Topics with their boxes, from the HTML of the start page at `address`. */
  function read(page, address) {
    return [...page.querySelectorAll("section.topic")].map((section) => {
      const topic = { id: section.id, name: section.querySelector("h2").textContent.trim() };
      topic.boxes = [...section.querySelectorAll(".box")].map((box) => ({
        topic,
        element: box.closest("li"),
        url: new URL(box.getAttribute("href"), address),
        name: box.querySelector("strong").textContent,
        about: box.querySelector("span").textContent,
        picture: new URL(box.querySelector("img").getAttribute("src"), address).href,
      }));
      return topic;
    });
  }

  const folder = (url) => url.pathname.replace(/index\.html$/, "");

  function build() {
    for (const place of document.querySelectorAll("[data-icon]")) place.innerHTML = icon(place.dataset.icon);
    if (start) return;

    const links = [...document.querySelectorAll(".subtitle a")];
    const back = links.find((a) => a.textContent.includes("All demos"));
    if (!back) {
      document.documentElement.classList.remove("has-bar");
      return;
    }
    const hub = new URL(back.getAttribute("href"), document.baseURI);
    hub.hash = "";
    back.hidden = true;

    const home = make("a", { class: "bar-home", href: back.href, icon: "all" }, make("span", { text: "All demos" }));
    const title = document.querySelector("h1")?.textContent ?? document.title;
    const here = make("button", { class: "bar-here", type: "button", "aria-haspopup": "dialog", hidden: "" });
    const steps = ["left", "right"].map((way) => make("a", { class: "bar-step", icon: way, hidden: "" }));
    const find = make("button", { class: "bar-find", type: "button", "aria-label": "Find a demo", title: "Find a demo ( / )", icon: "search", hidden: "" });
    const bar = make("header", { class: "site-bar" }, home, here, make("span", { class: "bar-space" }), find, ...steps);
    const theme = document.getElementById("theme-toggle-container");
    if (theme) bar.append(theme);
    document.body.prepend(bar);

    fetch(hub)
      .then((answer) => (answer.ok ? answer.text() : Promise.reject(new Error(answer.statusText))))
      .then((html) => {
        const topics = read(new DOMParser().parseFromString(html, "text/html"), hub);
        if (topics.length) fill(topics, { hub, home, here, steps, find, title });
      })
      .catch(() => {}); // The demo is served alone. The link back is all there is.
  }

  /** Adds everything that needs the list of demos. */
  function fill(topics, { hub, home, here, steps, find }) {
    const all = topics.flatMap((topic) => topic.boxes);
    const own = all.filter((box) => folder(box.url) === folder(location));
    if (!own.length) return;

    const field = make("input", { type: "search", placeholder: "Find a demo, for example AVBD", "aria-label": "Find a demo" });
    const close = make("button", { type: "button", class: "menu-close", "aria-label": "Close", icon: "close" });
    const list = make("div", { class: "menu-topics", role: "group", "aria-label": "Topics" });
    const boxes = make("ul", { class: "menu-boxes", role: "list" });
    const none = make("p", { class: "menu-none", role: "status" });
    const menu = make("dialog", { class: "site-menu", "aria-label": "All demos" },
      make("div", { class: "menu-head" }, make("label", { class: "menu-search", icon: "search" }, field), close),
      make("div", { class: "menu-body" }, list, make("div", { class: "menu-side" }, boxes, none)));
    document.body.append(menu);
    const more = document.querySelector("nav.neighbors") ?? make("nav", { class: "neighbors", "aria-label": "More algorithms" });
    if (!more.isConnected) menu.before(more);

    let current;
    let shown;

    const buttons = topics.map((topic) => {
      const button = make("button", { type: "button", icon: topic.id, text: topic.name });
      button.addEventListener("click", () => {
        field.value = "";
        show(topic);
      });
      return button;
    });
    list.append(...buttons);

    function card(box) {
      const picture = make("img", { src: box.picture, alt: "", width: 320, height: 180, loading: "lazy" });
      const link = make("a", { class: "box", href: box.url.href }, picture, make("strong", { text: box.name }), make("span", { text: box.about }));
      if (box === current) link.setAttribute("aria-current", "page");
      return link;
    }

    /** Shows the boxes of a topic, or everything that fits to the search. */
    function show(topic) {
      shown = topic ?? shown;
      const words = field.value.trim();
      const found = words ? search(all, words) : shown.boxes;
      buttons.forEach((button, i) => button.setAttribute("aria-pressed", String(!words && topics[i] === shown)));
      boxes.replaceChildren(...found.map((box) => make("li", {}, card(box))));
      none.textContent = found.length ? "" : `No demo fits “${words}”. Try a shorter word.`;
    }

    /** Finds out which demo this is. Several demos can share a page and differ after the #. */
    function locate() {
      current = own.find((box) => box.url.hash === location.hash) ?? own[0];
      const { topic, name } = current;
      home.href = `${hub.href}#${topic.id}`;
      here.innerHTML = icon(topic.id);
      here.append(make("span", { class: "bar-topic", text: topic.name }), make("b", { text: name }));
      here.insertAdjacentHTML("beforeend", icon("down"));
      here.setAttribute("aria-label", `${topic.name}, ${name}: choose another demo`);
      const at = all.indexOf(current);
      const next = [all.at(at - 1), all[(at + 1) % all.length]];
      const words = ["Previous", "Next"];
      steps.forEach((step, i) => {
        step.href = next[i].url.href;
        step.title = `${words[i]}: ${next[i].name}`;
        step.setAttribute("aria-label", step.title);
      });
      more.replaceChildren(...next.map((box, i) => {
        const link = make("a", { class: `neighbor ${i ? "after" : "before"}`, href: box.url.href },
          make("img", { src: box.picture, alt: "", width: 320, height: 180, loading: "lazy" }),
          make("span", { class: "neighbor-text" }, make("span", { text: words[i] }), make("strong", { text: box.name })));
        link.insertAdjacentHTML(i ? "beforeend" : "afterbegin", icon(i ? "right" : "left"));
        return link;
      }));
      if (menu.open) menu.close();
    }

    function open(typing) {
      field.value = "";
      show(current.topic);
      menu.showModal();
      if (typing) field.focus();
      else buttons[topics.indexOf(current.topic)].focus();
    }

    here.addEventListener("click", () => open(false));
    find.addEventListener("click", () => open(true));
    close.addEventListener("click", () => menu.close());
    menu.addEventListener("click", (e) => e.target === menu && menu.close()); // Next to the menu.
    field.addEventListener("input", () => show());
    field.addEventListener("keydown", (e) => {
      if (e.key === "Enter") boxes.querySelector("a")?.click();
    });
    addEventListener("keydown", (e) => {
      const typing = e.target.closest?.("input, select, textarea, [contenteditable]");
      if (e.key !== "/" || typing || menu.open || e.ctrlKey || e.metaKey || e.altKey) return;
      e.preventDefault();
      open(true);
    });
    addEventListener("hashchange", locate);
    locate();
    for (const part of [here, find, ...steps]) part.hidden = false;
  }

  window.dimensionNav = { icon, read, search };
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", build);
  else build();
})();
