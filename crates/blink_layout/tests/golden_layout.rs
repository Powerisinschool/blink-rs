//! Golden layout tests.
//!
//! Each fixture `tests/fixtures/<name>.{html,css}` is laid out and dumped as an
//! indented text tree (one line per fragment: label, absolute origin, size).
//! Paint-aware fixtures also include text colors and resolved border colors.
//! The dump is compared with `tests/fixtures/<name>.expected.txt`.
//!
//! To accept an intentional change, regenerate the expected files and review the diff:
//!
//!     BLESS=1 cargo test -p blink_layout --test golden_layout

use blink_css::{CSSStyleSheet, parse_css_into_stylesheet};
use blink_dom::Dom;
use blink_html::parse_html;
use blink_layout::layout::ConstraintSpace;
use blink_layout::layout::LayoutContext;
use blink_layout::layout::{FragmentArena, FragmentKind, LayoutFragment, LayoutFragmentId};
use blink_layout::style::context::StyleContext;
use blink_layout::style::{Color, StyleCache};
use std::env;
use std::fmt::Write;
use std::fs;
use std::path::PathBuf;

/// Viewport used for every golden test.
const VIEWPORT: (f32, f32) = (800.0, 600.0);

fn layout_fixture(html: &str, css: &str) -> (Dom, FragmentArena, StyleCache) {
    let dom = parse_html(html);
    let Some(virtual_root_id) = dom.root_node_id() else {
        panic!("Document should have a root node");
    };

    let mut stylesheet = CSSStyleSheet::new();
    parse_css_into_stylesheet(css, &mut stylesheet);

    let space = ConstraintSpace::from(VIEWPORT);

    let mut prop_interner = blink_layout::style::custom_properties::PropInterner::new();
    let custom_prop_table = blink_layout::style::custom_properties::CustomPropTable::build(
        virtual_root_id,
        &dom,
        &stylesheet,
        &mut prop_interner,
    );
    let ctx = StyleContext::new(&dom, &stylesheet, &custom_prop_table, &prop_interner);
    let style_cache = ctx.compute_styles(virtual_root_id, Some(dom.nodes_len()));
    let mut ctx = LayoutContext {
        dom: &dom,
        style_cache: &style_cache, // Initialize StyleCache with the number of nodes in the DOM
        text_measurer: &blink_layout::layout::FixedWidth {},
    };

    let arena = ctx.build_layout_tree(space);

    (dom, arena, style_cache)
}

/// `div#app-root`, `span.nav-item`, `div.menu-link.active`, `p`, ...
fn label(dom: &Dom, id: blink_dom::DomNodeId) -> String {
    let mut s = dom.node_tag_name(id).unwrap_or("#text").to_string();

    if let Some(attrs) = dom.get_attributes(id) {
        for attr in attrs {
            match &*attr.name.local {
                "id" => {
                    s.push('#');
                    s.push_str(&attr.value);
                }
                "class" => {
                    for class in attr.value.split_whitespace() {
                        s.push('.');
                        s.push_str(class);
                    }
                }
                _ => {}
            }
        }
    }
    s
}

fn dump(dom: &Dom, arena: &FragmentArena, paint: Option<&StyleCache>) -> String {
    let mut out = String::new();
    if let Some(root_id) = arena.get_root() {
        dump_node(dom, arena, root_id, 0, (0.0, 0.0), paint, &mut out);
    }

    out
}

fn dump_node(
    dom: &Dom,
    arena: &FragmentArena,
    fragment_id: LayoutFragmentId,
    depth: usize,
    parent_origin: (f32, f32),
    paint: Option<&StyleCache>,
    out: &mut String,
) {
    let fragment = &arena
        .get_fragment(fragment_id)
        .expect("fragment index out of bounds");
    let abs_x = parent_origin.0 + fragment.origin().x;
    let abs_y = parent_origin.1 + fragment.origin().y;

    let name = fragment
        .dom_node
        .map(|id| label(dom, id))
        .unwrap_or_else(|| "<anonymous>".to_string());

    write!(
        out,
        "{}{} @ ({:.1}, {:.1}) {:.1}x{:.1}",
        "  ".repeat(depth),
        name,
        abs_x,
        abs_y,
        fragment.width(),
        fragment.height(),
    )
    .unwrap();

    if let Some(style_cache) = paint {
        dump_paint(fragment, style_cache, out);
    }
    out.push('\n');

    let mut child = fragment.first_child();
    while let Some(child_id) = child {
        dump_node(dom, arena, child_id, depth + 1, (abs_x, abs_y), paint, out);
        child = arena.get_fragment(child_id).unwrap().next_sibling();
    }
}

fn rgba_hex(color: Color) -> String {
    format!(
        "#{:02x}{:02x}{:02x}{:02x}",
        color.red(),
        color.green(),
        color.blue(),
        color.alpha(),
    )
}

fn dump_paint(fragment: &LayoutFragment, style_cache: &StyleCache, out: &mut String) {
    match &fragment.kind {
        FragmentKind::Text(text) => {
            let style = fragment
                .get_style_from_cache(style_cache)
                .unwrap_or_else(|| panic!("text fragment {text:?} has no computed style"));
            write!(out, " color={}", rgba_hex(style.color)).unwrap();
        }
        FragmentKind::Box => {
            if let Some(style) = fragment.get_style_from_cache(style_cache) {
                let border = style.border;
                let widths = border.widths();
                if [widths.top, widths.right, widths.bottom, widths.left]
                    .into_iter()
                    .any(|width| width > 0.0)
                {
                    let colors = [border.top, border.right, border.bottom, border.left]
                        .map(|side| rgba_hex(side.color.resolve(style.color)));
                    write!(out, " border={}", colors.join(",")).unwrap();
                }
            }
        }
        FragmentKind::Line => {}
    }
}

fn assert_golden(name: &str) {
    assert_golden_fixture(name, false);
}

fn assert_golden_paint(name: &str) {
    assert_golden_fixture(name, true);
}

fn assert_golden_fixture(name: &str, include_paint: bool) {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let read = |ext: &str| {
        let path = dir.join(format!("{name}.{ext}"));
        fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
    };

    let html = read("html");
    let css = read("css");
    let (dom, arena, style_cache) = layout_fixture(&html, &css);
    let actual = dump(&dom, &arena, include_paint.then_some(&style_cache));

    let expected_path = dir.join(format!("{name}.expected.txt"));

    if env::var_os("BLESS").is_some() {
        fs::write(&expected_path, &actual).unwrap();
        return;
    }

    let expected = fs::read_to_string(&expected_path).unwrap_or_else(|_| {
        panic!(
            "missing {}; create it with BLESS=1 and review it",
            expected_path.display()
        )
    });

    assert_eq!(
        expected.replace("\r\n", "\n"),
        actual,
        "layout for fixture `{name}` changed. If intentional, re-run with BLESS=1 and review the diff."
    );
}

#[test]
fn basic_page() {
    assert_golden("basic");
}

#[test]
fn inline_wrapping() {
    assert_golden("inline_wrapping");
}

#[test]
fn mixed_block_inline() {
    assert_golden("mixed_block_inline");
}

#[test]
fn nested_inline() {
    assert_golden("nested_inline");
}

#[test]
fn display_none() {
    assert_golden("display_none");
}

#[test]
fn box_model() {
    assert_golden("box_model");
}

#[test]
fn text_color() {
    assert_golden_paint("text_color");
}
