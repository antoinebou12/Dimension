/**
 * Shows one demo of a page: `ml/#sec-kmeans` shows only K-means, with its own title. Without a
 * section in the address, the page shows all of its demos.
 */
(function () {
  const sections = [...document.querySelectorAll("section.section[id^='sec-']")];
  const heading = document.querySelector("h1");
  const title = document.title;
  const headingText = heading.textContent;
  // "mathlib: ML (K-means, PCA)" is "ML" in front of the name of a demo.
  const short = headingText.split(": ").pop();
  // The link back leads to the topic of the page, or to the one that a section names in `data-topic`.
  const back = document.querySelector(".subtitle a[href*='#']");
  const topic = back?.hash;
  if (sections.length < 2) return;

  const nameOf = (section) => {
    const h2 = section.querySelector("h2").cloneNode(true);
    h2.querySelector(".badge")?.remove();
    return h2.textContent.trim();
  };

  function show() {
    const at = sections.findIndex((section) => `#${section.id}` === location.hash);
    const one = at >= 0;
    sections.forEach((section, i) => (section.hidden = one && i !== at));
    document.body.classList.toggle("single", one);
    const name = one ? nameOf(sections[at]) : "";
    heading.textContent = one ? `${short}: ${name}` : headingText;
    document.title = one ? `${short}: ${name}` : title;
    if (back) back.hash = (one && sections[at].dataset.topic) || topic;
    if (one) scrollTo(0, 0);
  }
  addEventListener("hashchange", show);
  show();
})();
