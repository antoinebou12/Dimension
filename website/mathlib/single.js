/**
 * Shows one demo of a page: `ml/#sec-kmeans` shows only K-means, with its own title. Without a
 * section in the address, the page shows all of its demos.
 */
(function () {
  const sections = [...document.querySelectorAll("section.section[id^='sec-']")];
  const heading = document.querySelector("h1");
  const title = document.title;
  const headingText = heading.textContent;
  // The link back leads to the topic of the page, or to the one that a section names in `data-topic`.
  const back = document.querySelector(".subtitle a[href*='#']");
  const topic = back?.hash;
  if (sections.length < 2) return;

  const nameOf = (section) => {
    const h2 = section.querySelector("h2").cloneNode(true);
    h2.querySelector(".badge")?.remove();
    return h2.textContent.trim();
  };

  const nav = document.createElement("nav");
  nav.className = "neighbors";
  nav.setAttribute("aria-label", "More demos");
  document.body.insertBefore(nav, sections.at(-1).nextElementSibling);
  const link = (section, text) => {
    const a = document.createElement(section ? "a" : "span");
    if (section) {
      a.href = `#${section.id}`;
      a.textContent = text(nameOf(section));
    }
    return a;
  };

  function show() {
    const at = sections.findIndex((section) => `#${section.id}` === location.hash);
    const one = at >= 0;
    sections.forEach((section, i) => (section.hidden = one && i !== at));
    document.body.classList.toggle("single", one);
    const name = one ? nameOf(sections[at]) : "";
    heading.textContent = one ? `${headingText} — ${name}` : headingText;
    document.title = one ? `${title.split(" (")[0]} — ${name}` : title;
    nav.replaceChildren(...(one ? [link(sections[at - 1], (n) => `← ${n}`), link(sections[at + 1], (n) => `${n} →`)] : []));
    if (back) back.hash = (one && sections[at].dataset.topic) || topic;
    if (one) scrollTo(0, 0);
  }
  addEventListener("hashchange", show);
  show();
})();
