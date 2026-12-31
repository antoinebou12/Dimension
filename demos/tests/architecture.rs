//! Checks how the parts of the repository fit together. They only read files.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn read(path: &str) -> String {
    fs::read_to_string(root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// Crates of this repository that a crate needs outside of its own tests and benches.
fn dependencies(krate: &str) -> BTreeSet<String> {
    let manifest = read(&format!("{krate}/Cargo.toml"));
    let mut found = BTreeSet::new();
    let mut section = "";
    for line in manifest.lines() {
        if line.starts_with('[') {
            section = line;
        } else if section.ends_with("dependencies]")
            && !section.contains("dev-")
            && line.contains("path = \"..")
        {
            found.insert(line.split([' ', '=']).next().unwrap().to_owned());
        }
    }
    found
}

/// Values of an HTML attribute, in order.
fn attributes<'a>(html: &'a str, name: &str) -> Vec<&'a str> {
    let start = format!("{name}=\"");
    html.split(&start)
        .skip(1)
        .map(|rest| rest.split('"').next().unwrap())
        .collect()
}

#[test]
fn library_crates_only_depend_on_lower_layers() {
    let allowed: [(&str, &[&str]); 8] = [
        ("algorithms", &[]),
        ("mathlib", &[]),
        ("collision", &["mathlib"]),
        ("kinematics", &["mathlib"]),
        ("parse", &["mathlib", "algorithms"]),
        ("physics", &["mathlib", "collision"]),
        ("geometry", &["mathlib", "collision", "parse"]),
        ("render", &["mathlib", "collision", "parse", "algorithms"]),
    ];
    for (krate, lower) in allowed {
        for dependency in dependencies(krate) {
            assert!(
                lower.contains(&dependency.as_str()),
                "{krate} must not depend on {dependency}"
            );
        }
    }
}

#[test]
fn the_algorithms_need_no_other_library() {
    let manifest = read("algorithms/Cargo.toml");
    let (_, rest) = manifest.split_once("[dependencies]").unwrap();
    let dependencies = rest.split("\n[").next().unwrap().trim();
    assert!(dependencies.is_empty(), "{dependencies}");
}

#[test]
fn engines_work_without_a_renderer_or_a_browser() {
    for krate in ["collision", "physics", "kinematics", "geometry"] {
        let manifest = read(&format!("{krate}/Cargo.toml"));
        let only_on_request = ["wasm-bindgen", "wgpu"];
        for line in manifest
            .lines()
            .filter(|l| only_on_request.iter().any(|name| l.starts_with(name)))
        {
            assert!(line.contains("optional = true"), "{krate}: {line}");
        }
    }
}

/// Name and HTML of each algorithm page in `demos/wasm-demo`.
fn pages() -> Vec<(String, String)> {
    let mut found: Vec<_> = fs::read_dir(root().join("demos/wasm-demo"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.join("index.html").is_file())
        .map(|path| {
            let name = path.file_name().unwrap().to_str().unwrap().to_owned();
            let html = read(&format!("demos/wasm-demo/{name}/index.html"));
            (name, html)
        })
        .collect();
    found.sort();
    assert!(!found.is_empty());
    found
}

#[test]
fn every_demo_has_a_module_and_a_page() {
    let pages = pages();
    let shown: BTreeSet<_> = pages
        .iter()
        .flat_map(|(_, html)| attributes(html, "data-demo"))
        .map(|name| format!("{name}.js"))
        .collect();
    let files: BTreeSet<_> = fs::read_dir(root().join("demos/wasm-demo/js/demos"))
        .unwrap()
        .map(|f| f.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(files, shown);
    for file in files {
        let source = read(&format!("demos/wasm-demo/js/demos/{file}"));
        assert!(source.contains("export function mount("), "{file}");
    }
}

#[test]
fn every_page_has_a_box_and_shares_the_style_of_the_site() {
    let hub = read("website/index.html");
    for (name, html) in pages() {
        assert!(
            hub.contains(&format!("href=\"demos/{name}/")),
            "no box for {name}"
        );
        for file in ["demo.css", "theme.js", "nav.js", "icon.svg"] {
            let shared = format!("../../mathlib/{file}");
            assert!(html.contains(&shared), "{name}: {shared}");
            read(&format!("mathlib/demo/wasm-demo/{file}"));
        }
        // Links to other algorithms and to files of the page.
        for link in attributes(&html, "href")
            .into_iter()
            .chain(attributes(&html, "src"))
        {
            let Some(link) = link.strip_prefix("../").filter(|l| !l.starts_with("../")) else {
                continue;
            };
            let target = root()
                .join("demos/wasm-demo")
                .join(link.split('#').next().unwrap());
            assert!(target.exists(), "{name}: {link}");
        }
    }
}

#[test]
fn every_box_has_its_picture() {
    for picture in attributes(&read("website/index.html"), "src") {
        if picture.starts_with("pictures/") {
            assert!(root().join("website").join(picture).is_file(), "{picture}");
        }
    }
}

#[test]
fn every_mesh_algorithm_has_a_page() {
    let text: String = pages().into_iter().map(|(_, html)| html).collect();
    let library = read("geometry/src/lib.rs");
    let exported: Vec<_> = library
        .split("pub use ")
        .skip(1)
        .flat_map(|line| {
            line.split(';')
                .next()
                .unwrap()
                .split([':', '{', '}', ',', ' ', '\n'])
        })
        .filter(|name| name.contains('_') && !name.starts_with("half_edge"))
        .collect();
    assert!(exported.len() >= 10, "{exported:?}");
    for name in exported {
        assert!(text.contains(name), "no page mentions geometry::{name}");
    }
}

#[test]
fn the_pages_explain_every_solver() {
    let text: String = pages().into_iter().map(|(_, html)| html).collect();
    let text = text.to_lowercase();
    let solvers = physics::SolverKind::ALL.map(|k| k.name());
    let soft = physics::SoftSolverKind::ALL.map(|k| k.name());
    let arms = kinematics::IkMethod::ALL.map(|k| k.name());
    for name in solvers.iter().chain(&soft).chain(&arms) {
        let known = [
            name.to_string(),
            name.replace('-', " "),
            name.replace('-', " + "),
        ];
        assert!(
            known.iter().any(|n| text.contains(n)),
            "no page mentions {name}"
        );
    }
    let hub = read("website/index.html");
    for method in arms {
        assert!(
            hub.contains(&format!("href=\"demos/ik/#{method}\"")),
            "no box for {method}"
        );
    }
}

#[test]
fn every_published_demo_is_copied_and_linked() {
    let hub = read("website/index.html");
    let populate = read(".github/scripts/website-populate.sh");
    for demo in read(".github/website-demos.txt").lines() {
        let demo = demo.trim();
        if demo.is_empty() || demo.starts_with('#') {
            continue;
        }
        // An old address may lead to the page that took its place.
        let linked = hub.contains(&format!("href=\"{demo}/"))
            || read(&format!("website/{demo}/index.html")).contains("http-equiv=\"refresh\"");
        assert!(linked, "hub: {demo}");
        assert!(
            populate.contains(&format!("website/{demo}")),
            "copy: {demo}"
        );
    }
}

/// Whether a link of the hub is no page, but a style or an icon.
fn is_file(link: &str) -> bool {
    [".css", ".svg", ".png"]
        .iter()
        .any(|ending| link.ends_with(ending))
}

/// Folder of the sources behind an address of the website, for example `mathlib/graph/`.
fn source_of(address: &str) -> String {
    let (demo, rest) = address.split_once('/').unwrap();
    let folder = ["demo/wasm-demo", "wasm-demo"]
        .map(|part| format!("{demo}/{part}"))
        .into_iter()
        .find(|folder| root().join(folder).join(rest).join("index.html").is_file());
    match folder {
        Some(folder) => format!("{folder}/{rest}index.html"),
        None => format!("website/{demo}-index.html"),
    }
}

#[test]
fn every_box_opens_an_existing_demo() {
    let hub = read("website/index.html");
    let addresses: Vec<_> = attributes(&hub, "href")
        .into_iter()
        .filter(|link| link.contains("/") && !is_file(link))
        .collect();
    let different: BTreeSet<_> = addresses.iter().collect();
    assert_eq!(
        addresses.len(),
        different.len(),
        "two boxes lead to one demo"
    );
    for address in addresses {
        let (page, section) = address.split_once('#').unwrap_or((address, ""));
        let html = read(&source_of(page));
        if section.starts_with("sec-") {
            assert!(html.contains(&format!("id=\"{section}\"")), "{address}");
        }
        assert!(
            html.contains("← All demos</a>"),
            "{address} does not lead back"
        );
        // The Studio has its own menu in place of the bar.
        if page == "editor/" {
            let menu = read("editor/wasm-demo/js/commands.js");
            assert!(
                menu.contains(
                    r#"items("demos", "welcome", "-", "tutorial", "shortcuts", "theme")"#
                )
            );
            continue;
        }
        assert!(
            html.contains("id=\"theme-toggle-container\"") && html.contains("theme.js\""),
            "{address} has no dark mode button"
        );
        assert!(html.contains("nav.js\""), "{address} has no bar on top");
    }
}

/// Nobody notices when a renamed folder breaks a link from outside of the website.
#[test]
fn every_link_of_a_readme_opens_an_existing_demo() {
    let topics = read("website/index.html");
    for file in ["README.md", "algorithms/README.md"] {
        let text = read(file);
        let links = text
            .split("https://antoinebou12.github.io/Dimension/")
            .skip(1)
            .map(|rest| rest.split(['"', ')', '>', ' ']).next().unwrap());
        for link in links {
            let (page, section) = link.split_once('#').unwrap_or((link, ""));
            if page.is_empty() {
                let known = section.is_empty() || topics.contains(&format!("id=\"{section}\""));
                assert!(known, "{file}: no topic {section}");
            } else {
                let source = source_of(page);
                assert!(root().join(&source).is_file(), "{file}: {link}");
            }
        }
    }
}

#[test]
fn every_page_has_a_title_of_its_own() {
    let mut titles = BTreeMap::new();
    for address in attributes(&read("website/index.html"), "href") {
        let page = address.split('#').next().unwrap();
        if !page.ends_with('/') {
            continue;
        }
        let source = source_of(page);
        let html = read(&source);
        let title = html.split("<title>").nth(1).expect(&source);
        let title = title.split("</title>").next().unwrap().to_owned();
        assert!(!title.contains('—'), "{source}: {title}");
        let other = titles.insert(title, source.clone());
        assert!(
            other.as_ref().is_none_or(|other| *other == source),
            "{source} has the title of {other:?}"
        );
    }
    assert!(titles.len() > 50, "{} titles", titles.len());
}

#[test]
fn every_math_demo_has_a_box() {
    let hub = read("website/index.html");
    for entry in fs::read_dir(root().join("mathlib/demo/wasm-demo")).unwrap() {
        let page = entry.unwrap().path();
        if !page.join("index.html").is_file() {
            continue;
        }
        let name = page.file_name().unwrap().to_str().unwrap();
        let html = read(&format!("mathlib/demo/wasm-demo/{name}/index.html"));
        let sections: Vec<_> = attributes(&html, "id")
            .into_iter()
            .filter(|id| id.starts_with("sec-"))
            .collect();
        if sections.len() < 2 {
            assert!(
                hub.contains(&format!("href=\"mathlib/{name}/\"")),
                "no box for {name}"
            );
            continue;
        }
        assert!(
            html.contains("../single.js"),
            "{name} cannot show one demo alone"
        );
        for section in sections {
            let address = format!("href=\"mathlib/{name}/#{section}\"");
            assert!(hub.contains(&address), "no box for {name}/#{section}");
        }
    }
}

#[test]
fn every_topic_has_a_button() {
    let hub = read("website/index.html");
    let icons = read("mathlib/demo/wasm-demo/nav.js");
    for topic in attributes(&hub, "data-icon") {
        assert!(
            icons.contains(&format!("    {topic}: '<")),
            "no icon for {topic}"
        );
    }
    let buttons: Vec<_> = attributes(&hub, "href")
        .into_iter()
        .filter_map(|link| link.strip_prefix('#'))
        .filter(|id| *id != "all")
        .collect();
    let topics: Vec<_> = hub
        .split("<section ")
        .skip(1)
        .map(|section| attributes(section, "id")[0])
        .collect();
    assert_eq!(buttons, topics);
}

/// `.gitignore` drops HTML files unless a rule keeps them, and a dropped page only breaks the
/// published website.
/// Files that a text in Markdown links to, with the folder of the text in front.
fn links(text: &Path) -> Vec<PathBuf> {
    let content = fs::read_to_string(text).unwrap_or_else(|e| panic!("{}: {e}", text.display()));
    let targets = content.split("](").skip(1);
    targets
        .filter_map(|rest| rest.split([')', '#']).next())
        .filter(|target| !target.is_empty() && !target.contains("://"))
        .map(|target| text.parent().unwrap().join(target))
        .collect()
}

#[test]
fn every_folder_has_a_guide_that_leads_somewhere() {
    let map = links(&root().join("AGENTS.md"));
    let mut guides = vec![root().join("AGENTS.md")];
    for folder in fs::read_dir(root()).unwrap() {
        let folder = folder.unwrap();
        let name = folder.file_name().into_string().unwrap();
        let ours = ["website", "e2e", "docs"].contains(&name.as_str());
        if !ours && !folder.path().join("Cargo.toml").exists() {
            continue;
        }
        let guide = root().join(&name).join("AGENTS.md");
        assert!(guide.exists(), "{name} has no AGENTS.md");
        assert!(map.contains(&guide), "AGENTS.md does not mention {name}");
        guides.push(guide);
    }
    assert!(guides.len() > 15, "{guides:?}");
    let skill = root().join(".skill/dimension-repo");
    guides.extend(["SKILL.md", "studio-scenes.md"].map(|name| skill.join(name)));
    for guide in guides {
        for link in links(&guide) {
            // A submodule that nobody has fetched is an empty folder.
            assert!(link.exists(), "{}: {}", guide.display(), link.display());
        }
    }
}

#[test]
fn git_keeps_every_page() {
    let hub = read("website/index.html");
    let mut files: BTreeSet<_> = attributes(&hub, "href")
        .into_iter()
        .filter(|link| link.contains('/') && !is_file(link))
        .map(|link| source_of(link.split('#').next().unwrap()))
        .collect();
    files.extend(
        attributes(&hub, "src")
            .into_iter()
            .filter(|link| link.starts_with("pictures/"))
            .map(|picture| format!("website/{picture}")),
    );
    assert!(files.len() > 80, "{}", files.len());
    let git = std::process::Command::new("git")
        .current_dir(root())
        .arg("check-ignore")
        .args(&files)
        .output();
    // Without git, for example in a container that has only the files, there is nothing to check.
    let Ok(output) = git else { return };
    let ignored = String::from_utf8_lossy(&output.stdout);
    assert!(ignored.is_empty(), ".gitignore drops {ignored}");
}
