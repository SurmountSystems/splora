//! Extra catalog rows for scanned selectors the hand-written files omit.
//!
//! Empty nesting shells are still selectors. Sass drops them, so they are
//! not compiled CSS. `leptos_css` stores a comment, not an invented `{}` block.
//! Existing rows whose `gpui` disagrees with `ScanKind` are rewritten here.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::style_rule::{GpuiOutcome, StyleRule};
use crate::style_scan::{ScanKind, ScannedRule, compiler_selector, scan_scss};

const NESTING_SHELL_CSS: &str = "/* nesting-shell */";
const EMPTY_PROPERTIES: &[(&str, &str)] = &[];

static COVERED: OnceLock<Vec<StyleRule>> = OnceLock::new();

pub fn with_scan_coverage(rules: Vec<&'static StyleRule>) -> Vec<&'static StyleRule> {
    COVERED
        .get_or_init(|| build_covered(&rules))
        .iter()
        .collect()
}

fn build_covered(catalog: &[&StyleRule]) -> Vec<StyleRule> {
    let (kinds, extras) = scan_coverage(catalog);
    let mut out = Vec::with_capacity(catalog.len() + extras.len());
    for rule in catalog {
        let mut copy = **rule;
        if let Some(kind) = kinds
            .get(rule.source_path)
            .and_then(|by_sel| by_sel.get(rule.selector_path))
        {
            copy.gpui = gpui_for_scan(*kind, Some(copy.gpui));
        }
        out.push(copy);
    }
    out.extend(extras);
    out
}

fn scan_coverage(
    catalog: &[&StyleRule],
) -> (HashMap<String, HashMap<String, ScanKind>>, Vec<StyleRule>) {
    let mut have: HashSet<(String, String)> = HashSet::new();
    for rule in catalog {
        have.insert((
            rule.source_path.to_string(),
            compiler_selector(rule.selector_path),
        ));
    }

    let root_rel = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../ref/mempool/frontend/src");
    let Ok(root) = root_rel.canonicalize() else {
        return (HashMap::new(), Vec::new());
    };

    let mut files = Vec::new();
    collect_scss(&root, &mut files);
    files.sort();

    let mut kinds: HashMap<String, HashMap<String, ScanKind>> = HashMap::new();
    let mut extras = Vec::new();
    let mut seen: HashSet<(String, String)> = HashSet::new();
    for file in &files {
        let source_path = relative_source(&root, file);
        let Ok(text) = fs::read_to_string(file) else {
            continue;
        };
        for scanned in scan_scss(&text) {
            let selector = compiler_selector(&scanned.selector_path);
            kinds
                .entry(source_path.clone())
                .or_default()
                .insert(selector.clone(), scanned.kind);
            if have.contains(&(source_path.clone(), selector.clone())) {
                continue;
            }
            if !seen.insert((source_path.clone(), selector.clone())) {
                continue;
            }
            extras.push(style_rule_from_scan(&source_path, scanned, selector));
        }
    }
    (kinds, extras)
}

fn gpui_for_scan(kind: ScanKind, current: Option<GpuiOutcome>) -> GpuiOutcome {
    match kind {
        ScanKind::Rule => GpuiOutcome::Paint,
        ScanKind::Pseudo => match current {
            Some(GpuiOutcome::NotAWidget { feature })
                if !feature.is_empty() && feature != "keyframes" =>
            {
                GpuiOutcome::NotAWidget { feature }
            }
            _ => GpuiOutcome::NotAWidget { feature: "pseudo" },
        },
        ScanKind::Keyframes => match current {
            Some(GpuiOutcome::NotAWidget { feature })
                if !feature.is_empty() && feature != "pseudo" =>
            {
                GpuiOutcome::NotAWidget { feature }
            }
            _ => GpuiOutcome::NotAWidget {
                feature: "keyframes",
            },
        },
    }
}

fn style_rule_from_scan(source_path: &str, scanned: ScannedRule, selector: String) -> StyleRule {
    let gpui = gpui_for_scan(scanned.kind, None);
    let (properties, leptos_css) = if scanned.properties.is_empty() {
        (EMPTY_PROPERTIES, NESTING_SHELL_CSS)
    } else {
        let css = leak_decl_css(&scanned.properties);
        (leak_props(scanned.properties), css)
    };
    StyleRule {
        source_path: leak_str(source_path.to_string()),
        selector_path: leak_str(selector),
        properties,
        leptos_css,
        gpui,
    }
}

fn leak_decl_css(properties: &[(String, String)]) -> &'static str {
    let mut css = String::new();
    for (index, (name, value)) in properties.iter().enumerate() {
        if index > 0 {
            css.push_str("; ");
        }
        css.push_str(name);
        css.push_str(": ");
        css.push_str(value);
    }
    if !css.is_empty() {
        css.push(';');
    }
    leak_str(css)
}

fn leak_props(properties: Vec<(String, String)>) -> &'static [(&'static str, &'static str)] {
    let leaked: Vec<(&'static str, &'static str)> = properties
        .into_iter()
        .map(|(name, value)| (leak_str(name), leak_str(value)))
        .collect();
    Box::leak(leaked.into_boxed_slice())
}

fn leak_str(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

fn collect_scss(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_scss(&path, out);
            continue;
        }
        let is_scss = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.ends_with(".scss"));
        if is_scss && path.is_file() {
            out.push(path);
        }
    }
}

fn relative_source(root: &Path, file: &Path) -> String {
    file.strip_prefix(root)
        .unwrap_or(file)
        .components()
        .map(|component| component.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}
