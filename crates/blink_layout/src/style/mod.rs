mod cascade;
pub mod context;
pub mod custom_properties;
mod matching;
pub mod types;

use blink_core::generator::Generation;
pub use types::{
    BorderSide, BorderStyle, Color, ComputedStyle, Display, DisplayInside, DisplayOutside,
    EdgeSizes, SpecifiedColor,
};

use blink_dom::DomNodeId;

pub struct ComputedStyleTag;
pub type ComputedStyleId = blink_core::base::Id<ComputedStyleTag>;

#[derive(Debug)]
pub struct StyleCache {
    styles: Vec<ComputedStyle>,
    node_cache: Vec<Option<(Generation, ComputedStyleId)>>,
}

impl Default for StyleCache {
    fn default() -> Self {
        Self::new(0)
    }
}

impl StyleCache {
    pub fn new(size: usize) -> Self {
        Self {
            styles: Vec::with_capacity(size),
            node_cache: vec![None; size],
        }
    }

    pub fn get_entry_for_node(&self, node: DomNodeId) -> Option<(ComputedStyleId, &ComputedStyle)> {
        let idx = node.slot();
        let g = node.generation();

        self.check_and_get(idx, g)
            .and_then(|style_id| self.get(style_id).map(|style| (style_id, style)))
    }

    pub fn get_for_node(&self, node: DomNodeId) -> Option<&ComputedStyle> {
        let idx = node.slot();
        let g = node.generation();

        self.check_and_get(idx, g)
            .and_then(|style_id| self.get(style_id))
    }

    pub fn id_for_node(&self, node: DomNodeId) -> Option<ComputedStyleId> {
        let idx = node.slot();
        let g = node.generation();

        self.check_and_get(idx, g)
    }

    // /// `insert_anonymous` inserts a new anonymous style into the cache and returns its `ComputedStyleId`.
    // /// This is useful for creating styles for elements that don't have a corresponding DOM node.
    // /// Returns `None` if the insertion fails (e.g., if the cache is full).
    // pub fn insert_anonymous(&mut self, style: ComputedStyle) -> Option<ComputedStyleId> {
    //     let id = ComputedStyleId::from_u32(self.styles.len() as u32)?;
    //     self.styles.push(style);
    //     Some(id)
    // }

    #[inline]
    pub fn get(&self, id: ComputedStyleId) -> Option<&ComputedStyle> {
        self.styles.get(id.get_index())
    }
}

// Private helper function to compute the style for a given node
impl StyleCache {
    fn check_and_get(&self, index: usize, generation: Generation) -> Option<ComputedStyleId> {
        if let Some(Some((cached_gen, style_id))) = self.node_cache.get(index)
            && *cached_gen == generation
        {
            return Some(*style_id);
        }
        None
    }

    fn insert(&mut self, node: DomNodeId, style: ComputedStyle) -> ComputedStyleId {
        let id = ComputedStyleId::from_usize(self.styles.len()).expect("ComputedStyleId overflow");
        self.styles.push(style);
        let idx = node.slot();
        let g = node.generation();
        if idx >= self.node_cache.len() {
            self.node_cache.resize(idx + 1, None);
        }
        self.node_cache[idx] = Some((g, id));
        id
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::context::StyleContext;
    use crate::style::custom_properties::{CustomPropTable, PropInterner};
    use crate::style::matching::tests::{DIV_TAG_INDEX, make_attr};
    use crate::style::types::SpecifiedColor;
    use blink_css::{CSSStyleSheet, parse_css_into_stylesheet};
    use blink_dom::{Dom, get_tag_index};

    /// Lazy helper to leak the table and interner so we don't have to manage lifetimes in the test
    fn make_test_ctx<'a>(dom: &'a Dom, stylesheet: &'a CSSStyleSheet) -> StyleContext<'a> {
        let table = Box::leak(Box::new(CustomPropTable::new()));
        let interner = Box::leak(Box::new(PropInterner::new()));
        StyleContext::new(dom, stylesheet, table, interner)
    }

    fn compute_parent_child_styles(
        parent_tag: &str,
        child_tag: &str,
        css: &str,
    ) -> (DomNodeId, DomNodeId, StyleCache) {
        let mut dom = Dom::new();
        let root = dom.add_element(0, None);
        let parent = dom.add_element(get_tag_index(parent_tag), None);
        let child = dom.add_element(get_tag_index(child_tag), None);

        dom.set_parent(child, parent).expect("Failed to set parent");
        dom.set_first_child(parent, Some(child))
            .expect("Failed to set first child");
        dom.set_parent(parent, root).expect("Failed to set parent");
        dom.set_first_child(root, Some(parent))
            .expect("Failed to set first child");

        let mut stylesheet = CSSStyleSheet::new();
        parse_css_into_stylesheet(css, &mut stylesheet);

        let ctx = make_test_ctx(&dom, &stylesheet);
        let style_cache = ctx.compute_styles(root, None);
        (parent, child, style_cache)
    }

    #[test]
    fn compute_style_for_element() {
        let mut dom = Dom::new();

        dom.ensure_tag_registered(DIV_TAG_INDEX);

        let div_attrs = vec![make_attr("id", "main")].into_boxed_slice();
        let div_node = dom.add_element(DIV_TAG_INDEX, Some(div_attrs));

        let mut stylesheet = CSSStyleSheet::new();
        parse_css_into_stylesheet("div { width: 100px; height: 100px; }", &mut stylesheet);

        let ctx = make_test_ctx(&dom, &stylesheet);
        let style_cache = ctx.compute_styles(div_node, None);

        let computed_style = style_cache.get_for_node(div_node).unwrap();
        assert_eq!(computed_style.width, Some(100.0));
        assert_eq!(computed_style.height, Some(100.0));
    }

    #[test]
    fn computes_absolute_font_size() {
        let mut dom = Dom::new();

        dom.ensure_tag_registered(DIV_TAG_INDEX);

        let div_attrs = vec![make_attr("id", "main")].into_boxed_slice();
        let div_node = dom.add_element(DIV_TAG_INDEX, Some(div_attrs));

        let mut stylesheet = CSSStyleSheet::new();
        parse_css_into_stylesheet("div { font-size: 24px; }", &mut stylesheet);

        let ctx = make_test_ctx(&dom, &stylesheet);
        let style_cache = ctx.compute_styles(div_node, None);

        let computed_style = style_cache.get_for_node(div_node).unwrap();
        assert_eq!(computed_style.font.size, 24.0);
    }

    #[test]
    fn preserves_valid_font_size_when_invalid_value_is_applied() {
        let mut dom = Dom::new();

        dom.ensure_tag_registered(DIV_TAG_INDEX);

        let div_attrs = vec![make_attr("id", "main")].into_boxed_slice();
        let div_node = dom.add_element(DIV_TAG_INDEX, Some(div_attrs));

        let mut stylesheet = CSSStyleSheet::new();
        parse_css_into_stylesheet(
            r#"
            div {
              font-size: 24px;
              font-size: -10px;
            }"#,
            &mut stylesheet,
        );

        let ctx = make_test_ctx(&dom, &stylesheet);
        let style_cache = ctx.compute_styles(div_node, None);

        let computed_style = style_cache.get_for_node(div_node).unwrap();
        assert_eq!(computed_style.font.size, 24.0);
    }

    #[test]
    fn computes_styles_for_descendants() {
        let (parent, child, style_cache) = compute_parent_child_styles(
            "div",
            "span",
            "div { width: 200px; } span { width: 100px; }",
        );

        assert_eq!(style_cache.get_for_node(parent).unwrap().width, Some(200.0));
        assert_eq!(style_cache.get_for_node(child).unwrap().width, Some(100.0));
    }

    #[test]
    fn inherits_from_parent() {
        let (parent, child, style_cache) = compute_parent_child_styles(
            "div",
            "span",
            "div { width: 300px; height: 50px; } span { width: 50px; all: inherit; height: 150px; }",
        );

        assert_eq!(style_cache.get_for_node(parent).unwrap().width, Some(300.0));
        assert_eq!(style_cache.get_for_node(parent).unwrap().height, Some(50.0));
        assert_eq!(style_cache.get_for_node(child).unwrap().width, Some(300.0));
        assert_eq!(style_cache.get_for_node(child).unwrap().height, Some(150.0));
    }

    #[test]
    fn inherits_color_by_default() {
        let (parent, child, style_cache) =
            compute_parent_child_styles("div", "span", "div { color: red; }");

        let expected_color = Color::new(255, 0, 0, 255);

        assert_eq!(
            style_cache.get_for_node(parent).unwrap().color,
            expected_color
        );
        assert_eq!(
            style_cache.get_for_node(child).unwrap().color,
            expected_color
        );
    }

    #[test]
    fn inherits_font_size_by_default() {
        let (parent, child, style_cache) =
            compute_parent_child_styles("div", "span", "div { font-size: 32px; }");

        assert_eq!(style_cache.get_for_node(parent).unwrap().font.size, 32.0);
        assert_eq!(style_cache.get_for_node(child).unwrap().font.size, 32.0);
    }

    #[test]
    fn font_size_declaration_overrides_parent() {
        let (parent, child, style_cache) = compute_parent_child_styles(
            "div",
            "span",
            r#"div { font-size: 32px; } span { font-size: 20px; }"#,
        );

        assert_eq!(style_cache.get_for_node(parent).unwrap().font.size, 32.0);
        assert_eq!(style_cache.get_for_node(child).unwrap().font.size, 20.0);
    }

    #[test]
    fn font_size_invalid_declaration_retains_inheritance() {
        let (parent, child, style_cache) = compute_parent_child_styles(
            "div",
            "span",
            r#" div { font-size: 32px; } span { font-size: -20px; }"#,
        );

        assert_eq!(style_cache.get_for_node(parent).unwrap().font.size, 32.0);
        assert_eq!(style_cache.get_for_node(child).unwrap().font.size, 32.0);
    }

    #[test]
    fn font_size_explicit_inherit() {
        let (parent, child, style_cache) = compute_parent_child_styles(
            "div",
            "span",
            r#" div { font-size: 32px; } span { font-size: 20px; font-size: inherit; }"#,
        );

        assert_eq!(style_cache.get_for_node(parent).unwrap().font.size, 32.0);
        assert_eq!(style_cache.get_for_node(child).unwrap().font.size, 32.0);
    }

    #[test]
    fn font_size_initial() {
        let (parent, child, style_cache) = compute_parent_child_styles(
            "div",
            "span",
            r#"
            div {
              font-size: 32px;
            }

            span {
              font-size: initial;
            }"#,
        );

        assert_eq!(style_cache.get_for_node(parent).unwrap().font.size, 32.0);
        assert_eq!(style_cache.get_for_node(child).unwrap().font.size, 16.0);
    }

    #[test]
    fn font_size_unset() {
        let (parent, child, style_cache) = compute_parent_child_styles(
            "div",
            "span",
            r#"
            div {
              font-size: 32px;
            }

            span {
              font-size: 20px;
              font-size: unset;
            }"#,
        );

        assert_eq!(style_cache.get_for_node(parent).unwrap().font.size, 32.0);
        assert_eq!(style_cache.get_for_node(child).unwrap().font.size, 32.0);
    }

    #[test]
    fn all_initial_resets_typography() {
        let (parent, child, style_cache) = compute_parent_child_styles(
            "div",
            "span",
            r#"
            div {
              font-size: 32px;
            }

            span {
              all: initial;
            }"#,
        );

        assert_eq!(style_cache.get_for_node(parent).unwrap().font.size, 32.0);
        assert_eq!(style_cache.get_for_node(child).unwrap().font.size, 16.0);
    }

    #[test]
    fn all_unset_resets_non_inherited_properties() {
        let (_, child, style_cache) = compute_parent_child_styles(
            "div",
            "span",
            r#"
            div {
                font-size: 32px;
                color: red;
                width: 300px;
            }

            span {
                font-size: 20px;
                color: blue;
                width: 100px;
                padding: 20px;

                all: unset;
            }"#,
        );

        assert_eq!(style_cache.get_for_node(child).unwrap().font.size, 32.0);
        assert_eq!(
            style_cache.get_for_node(child).unwrap().color,
            Color::new(255, 0, 0, 255)
        );
        assert_eq!(style_cache.get_for_node(child).unwrap().width, None);
        assert_eq!(
            style_cache.get_for_node(child).unwrap().padding,
            EdgeSizes::default()
        );
    }

    #[test]
    fn computes_font_size_absolute_units() {
        let cases = [
            ("24px", 24.0),
            ("18pt", 24.0),
            ("1.5pc", 24.0),
            ("0.25in", 24.0),
            ("0.635cm", 24.0),
            ("6.35mm", 24.0),
            ("25.4Q", 24.0),
        ];

        for (input, expected) in cases {
            let mut dom = Dom::new();
            dom.ensure_tag_registered(DIV_TAG_INDEX);
            let div_node = dom.add_element(DIV_TAG_INDEX, None);

            let mut stylesheet = CSSStyleSheet::new();
            let css = format!("div {{ font-size: {input}; }}");
            parse_css_into_stylesheet(&css, &mut stylesheet);

            let ctx = make_test_ctx(&dom, &stylesheet);
            let style_cache = ctx.compute_styles(div_node, None);

            let computed_style = style_cache.get_for_node(div_node).unwrap();
            assert!(
                (computed_style.font.size - expected).abs() < 1e-4,
                "Expected font-size for '{input}' to be {expected}, got {}",
                computed_style.font.size
            );
        }
    }

    #[test]
    fn rejects_negative_font_size_before_quantization() {
        let cases = ["-0.001px", "-0.0001cm"];

        for invalid_value in cases {
            let mut dom = Dom::new();
            dom.ensure_tag_registered(DIV_TAG_INDEX);

            let div_attrs = vec![make_attr("id", "main")].into_boxed_slice();
            let div_node = dom.add_element(DIV_TAG_INDEX, Some(div_attrs));

            let mut stylesheet = CSSStyleSheet::new();
            let css = format!(
                r#"
                div {{
                    font-size: 24px;
                    font-size: {invalid_value};
                }}"#
            );
            parse_css_into_stylesheet(&css, &mut stylesheet);

            let ctx = make_test_ctx(&dom, &stylesheet);
            let style_cache = ctx.compute_styles(div_node, None);

            let computed_style = style_cache.get_for_node(div_node).unwrap();
            assert_eq!(
                computed_style.font.size, 24.0,
                "Expected '{invalid_value}' to be rejected and preserve 24.0"
            );
        }
    }

    #[test]
    fn preserves_inherited_font_size_when_invalid_subpixel_value_is_applied() {
        let (parent, child, style_cache) = compute_parent_child_styles(
            "div",
            "span",
            r#"
            div {
                font-size: 18pt;
            }

            span {
                font-size: -0.001px;
            }"#,
        );

        assert_eq!(style_cache.get_for_node(parent).unwrap().font.size, 24.0);
        assert_eq!(style_cache.get_for_node(child).unwrap().font.size, 24.0);
    }

    #[test]
    fn computes_font_size_em() {
        let (parent, child, style_cache) = compute_parent_child_styles(
            "div",
            "span",
            r#"
            div {
                font-size: 20px;
            }

            span {
                font-size: 2em;
            }"#,
        );

        assert_eq!(style_cache.get_for_node(parent).unwrap().font.size, 20.0);
        assert_eq!(style_cache.get_for_node(child).unwrap().font.size, 40.0);
    }

    #[test]
    fn computes_font_size_percentage() {
        let (parent, child, style_cache) = compute_parent_child_styles(
            "div",
            "span",
            r#"
            div {
                font-size: 20px;
            }

            span {
                font-size: 150%;
            }"#,
        );

        assert_eq!(style_cache.get_for_node(parent).unwrap().font.size, 20.0);
        assert_eq!(style_cache.get_for_node(child).unwrap().font.size, 30.0);
    }

    #[test]
    fn relative_font_size_uses_parent_not_previous_declaration() {
        let cases = [
            ("30px", "2em", 40.0),
            ("2em", "3em", 60.0),
            ("30px", "150%", 30.0),
            ("200%", "150%", 30.0),
            ("2em", "150%", 30.0),
            ("150%", "2em", 40.0),
        ];

        for (first, second, expected) in cases {
            let css = format!(
                r#"
                div {{
                    font-size: 20px;
                }}

                span {{
                    font-size: {first};
                    font-size: {second};
                }}
                "#
            );

            let (parent, child, style_cache) = compute_parent_child_styles("div", "span", &css);

            assert_eq!(style_cache.get_for_node(parent).unwrap().font.size, 20.0);

            assert_eq!(
                style_cache.get_for_node(child).unwrap().font.size,
                expected,
                "Incorrect resolution for {first} followed by {second}"
            );
        }
    }

    #[test]
    fn relative_font_size_without_parent_uses_initial() {
        let cases = [("2em", 32.0), ("150%", 24.0), ("50%", 8.0)];

        for (input, expected) in cases {
            let css = format!("div {{ font-size: {input}; }}");

            let (parent, _, style_cache) = compute_parent_child_styles("div", "span", &css);

            assert_eq!(
                style_cache.get_for_node(parent).unwrap().font.size,
                expected,
                "Incorrect initial-relative font size for {input:?}"
            );
        }
    }

    #[test]
    fn font_size_resolution_overflow_preserves_valid_size() {
        let cases = ["1e38em", "1e40%"];

        for input in cases {
            let css = format!(
                r#"
            div {{
                font-size: 20px;
            }}

            span {{
                font-size: 24px;
                font-size: {input};
            }}
            "#
            );

            let (_, child, style_cache) = compute_parent_child_styles("div", "span", &css);

            assert_eq!(
                style_cache.get_for_node(child).unwrap().font.size,
                24.0,
                "Overflowing font size should not replace \
             the previous valid value: {input:?}"
            );
        }
    }

    #[test]
    fn computes_font_size_rem() {
        let mut dom = Dom::new();

        let vroot = dom.add_element(0, None);
        dom.set_virtual_root(vroot)
            .expect("Failed to set virtual root");

        let html = dom.add_element(get_tag_index("html"), None);
        let body = dom.add_element(get_tag_index("body"), None);
        let span = dom.add_element(get_tag_index("span"), None);

        dom.set_parent(html, vroot).expect("Failed to set parent");
        dom.set_first_child(vroot, Some(html))
            .expect("Failed to set first child");

        dom.set_parent(body, html).expect("Failed to set parent");
        dom.set_first_child(html, Some(body))
            .expect("Failed to set first child");

        dom.set_parent(span, body).expect("Failed to set parent");
        dom.set_first_child(body, Some(span))
            .expect("Failed to set first child");

        let mut stylesheet = CSSStyleSheet::new();
        let css = r#"
            :root {
                font-size: 30px;
                font-size: 2rem;
            }

            body {
                font-size: 20px;
            }

            span {
                font-size: 2rem;
            }
        "#;
        parse_css_into_stylesheet(css, &mut stylesheet);

        let ctx = make_test_ctx(&dom, &stylesheet);
        let style_cache = ctx.compute_styles(vroot, None);

        assert_eq!(style_cache.get_for_node(html).unwrap().font.size, 32.0);
        assert_eq!(style_cache.get_for_node(body).unwrap().font.size, 20.0);
        assert_eq!(style_cache.get_for_node(span).unwrap().font.size, 64.0);
    }

    #[test]
    fn inherits_custom_properties() {
        let mut dom = Dom::new();

        let root = dom.add_element(0, None);
        let parent = dom.add_element(get_tag_index("div"), None);
        let child = dom.add_element(get_tag_index("div"), None);

        dom.set_parent(child, parent).expect("Failed to set parent");
        dom.set_first_child(parent, Some(child))
            .expect("Failed to set first child");
        dom.set_parent(parent, root).expect("Failed to set parent");
        dom.set_first_child(root, Some(parent))
            .expect("Failed to set first child");

        let mut stylesheet = CSSStyleSheet::new();
        parse_css_into_stylesheet(
            ":root { --w: 100px } div { width: var(--w) }",
            &mut stylesheet,
        );

        let mut prop_interner = PropInterner::new();
        let custom_prop_table = CustomPropTable::build(root, &dom, &stylesheet, &mut prop_interner);

        let ctx = StyleContext::new(&dom, &stylesheet, &custom_prop_table, &prop_interner);
        let style_cache = ctx.compute_styles(root, None);

        assert_eq!(style_cache.get_for_node(child).unwrap().width, Some(100.0));
    }

    #[test]
    fn initial_color_is_opaque_black() {
        let (parent, child, style_cache) = compute_parent_child_styles(
            "div",
            "span",
            "div { color: red; } span { color: initial; }",
        );

        assert_eq!(
            style_cache.get_for_node(parent).unwrap().color,
            Color::new(255, 0, 0, 255)
        );
        assert_eq!(style_cache.get_for_node(child).unwrap().color, Color::BLACK,);
    }

    #[test]
    fn currentcolor_on_color_inherits() {
        let (parent, child, style_cache) = compute_parent_child_styles(
            "div",
            "span",
            "div { color: red; } span { color: currentcolor; }",
        );

        let expected_color = Color::new(255, 0, 0, 255);

        assert_eq!(
            style_cache.get_for_node(parent).unwrap().color,
            expected_color
        );
        assert_eq!(
            style_cache.get_for_node(child).unwrap().color,
            expected_color
        );
    }

    #[test]
    fn invalid_color_keeps_inherited() {
        let (parent, child, style_cache) = compute_parent_child_styles(
            "div",
            "span",
            "div { color: red; } span { color: invalid; }",
        );

        let expected_color = Color::new(255, 0, 0, 255);

        assert_eq!(
            style_cache.get_for_node(parent).unwrap().color,
            expected_color
        );
        assert_eq!(
            style_cache.get_for_node(child).unwrap().color,
            expected_color
        );
    }

    #[test]
    fn border_color_inherit_copies_specified_keyword() {
        let (_parent, child, style_cache) = compute_parent_child_styles(
            "div",
            "span",
            r#"
            div {
              border: 1px solid currentcolor;
              color: red;
            }
            span {
              border: 1px solid;
              border-color: inherit;
              color: green;
            }"#,
        );

        assert_eq!(
            style_cache.get_for_node(child).unwrap().border.top.color,
            SpecifiedColor::CurrentColor
        );
    }

    #[test]
    fn unset_resets_non_inherited_property() {
        let (parent, child, style_cache) = compute_parent_child_styles(
            "div",
            "span",
            "div { width: 100px; } span { width: 200px; width: unset; }",
        );

        assert_eq!(style_cache.get_for_node(parent).unwrap().width, Some(100.0));
        assert_eq!(style_cache.get_for_node(child).unwrap().width, None);
    }

    #[test]
    fn resolves_chained_and_cyclic_custom_properties() {
        let mut dom = Dom::new();
        let root = dom.add_element(0, None);

        // Add a child so we test inheritance + chaining together
        let child = dom.add_element(get_tag_index("div"), None);
        dom.set_parent(child, root).unwrap();
        dom.set_first_child(root, Some(child)).unwrap();

        let mut stylesheet = CSSStyleSheet::new();
        let css = "
        :root {
            --a: red;
            --b: var(--a);       /* Chained: should resolve to 'red' */
            --c: var(--b);       /* Chained: should resolve to 'red' */
            --cycle1: var(--cycle2);
            --cycle2: var(--cycle1); /* Cycle: should be Invalid */
        }
        div {
            color: var(--b);         /* Should resolve to 'red' */
            background-color: var(--cycle1); /* Should be Invalid/ignored */
        }";
        parse_css_into_stylesheet(css, &mut stylesheet);

        let mut interner = PropInterner::new();
        let table = CustomPropTable::build(root, &dom, &stylesheet, &mut interner);

        // Check the table directly first
        let a_id = interner.get("--a").unwrap();
        let b_id = interner.get("--b").unwrap();
        let c_id = interner.get("--c").unwrap();
        let cy1_id = interner.get("--cycle1").unwrap();

        assert_eq!(table.lookup(child.slot(), a_id), Some("red"));
        assert_eq!(
            table.lookup(child.slot(), b_id),
            Some("red"),
            "Chained var should resolve"
        );
        assert_eq!(
            table.lookup(child.slot(), c_id),
            Some("red"),
            "Chained var should resolve"
        );
        assert_eq!(
            table.lookup(child.slot(), cy1_id),
            None,
            "Cyclic var should be Invalid"
        );
    }

    #[test]
    fn resolves_despite_embedded_and_leading_whitespace_vars() {
        let mut dom = Dom::new();
        let root = dom.add_element(0, None);

        let child = dom.add_element(get_tag_index("div"), None);
        dom.set_parent(child, root).unwrap();
        dom.set_first_child(root, Some(child)).unwrap();

        let mut stylesheet = CSSStyleSheet::new();
        let css = "
        :root {
            --color: red;
            --shadow: 0 0 10px var(--color);
            --margin: var(--color) 10px;
        }";
        parse_css_into_stylesheet(css, &mut stylesheet);

        let mut interner = PropInterner::new();
        let table = CustomPropTable::build(root, &dom, &stylesheet, &mut interner);

        let color_id = interner.get("--color").expect("--color should be interned");
        let shadow_id = interner
            .get("--shadow")
            .expect("--shadow should be interned");
        let margin_id = interner
            .get("--margin")
            .expect("--margin should be interned");

        assert_eq!(table.lookup(child.slot(), color_id), Some("red"));
        assert_eq!(
            table.lookup(child.slot(), shadow_id),
            Some("0 0 10px red"),
            "var() embedded in the middle should resolve"
        );
        assert_eq!(
            table.lookup(child.slot(), margin_id),
            Some("red 10px"),
            "var() followed by more content should resolve"
        );
    }

    #[test]
    fn resolves_repeated_var_reference() {
        let mut dom = Dom::new();
        let root = dom.add_element(0, None);

        let child = dom.add_element(get_tag_index("div"), None);
        dom.set_parent(child, root).unwrap();
        dom.set_first_child(root, Some(child)).unwrap();

        let mut stylesheet = CSSStyleSheet::new();
        parse_css_into_stylesheet(
            ":root { --a: red; --b: var(--a) var(--a); }",
            &mut stylesheet,
        );

        let mut interner = PropInterner::new();
        let table = CustomPropTable::build(root, &dom, &stylesheet, &mut interner);

        let b_id = interner.get("--b").expect("--b interned");
        assert_eq!(
            table.lookup(child.slot(), b_id),
            Some("red red"),
            "repeated var() references must not trigger false cycle detection"
        );
    }

    #[test]
    fn resolves_given_fallback() {
        let mut dom = Dom::new();
        let root = dom.add_element(0, None);

        let child = dom.add_element(get_tag_index("div"), None);
        dom.set_parent(child, root).unwrap();
        dom.set_first_child(root, Some(child)).unwrap();

        let mut stylesheet = CSSStyleSheet::new();
        parse_css_into_stylesheet(
            ":root { --a: red; --b: var(--a, blue); --c: var(--nonexistent, green); }",
            &mut stylesheet,
        );

        let mut interner = PropInterner::new();
        let table = CustomPropTable::build(root, &dom, &stylesheet, &mut interner);

        let b_id = interner.get("--b").expect("--b interned");
        assert_eq!(
            table.lookup(child.slot(), b_id),
            Some("red"),
            "var() with a fallback should resolve to the primary value"
        );

        let c_id = interner.get("--c").expect("--c interned");
        assert_eq!(
            table.lookup(child.slot(), c_id),
            Some("green"),
            "var() with a fallback should resolve to the fallback value when the primary is missing"
        );
    }

    #[test]
    fn computes_styles_for_descendants_of_display_none() {
        let (parent, child, style_cache) = compute_parent_child_styles(
            "div",
            "span",
            "div { display: none; } span { width: 100px; }",
        );

        assert_eq!(
            style_cache.get_for_node(parent).unwrap().display,
            Display::None
        );
        assert_eq!(style_cache.get_for_node(child).unwrap().width, Some(100.0));
    }

    #[test]
    fn compute_style_cascade_overrides() {
        let mut dom = Dom::new();
        dom.ensure_tag_registered(DIV_TAG_INDEX);

        // Build Node: <div id="hero" class="banner">
        let attrs = vec![make_attr("id", "hero"), make_attr("class", "banner")].into_boxed_slice();

        let div_node = dom.add_element(DIV_TAG_INDEX, Some(attrs));

        // Create conflicting rules with varying specificities
        let mut stylesheet = CSSStyleSheet::new();
        let css = "
            div { width: 100px; height: 50px; display: inline; }
            .banner { width: 200px; display: block; }
            div#hero { width: 300px; }
        ";
        parse_css_into_stylesheet(css, &mut stylesheet);

        let ctx = make_test_ctx(&dom, &stylesheet);
        let style_cache = ctx.compute_styles(div_node, None);

        let computed = style_cache
            .get_for_node(div_node)
            .expect("Computed style should exist");

        assert_eq!(
            computed.height,
            Some(50.0),
            "Height should be inherited from the base tag rule"
        );

        assert_eq!(
            computed.display,
            Display::BLOCK,
            "Class rule should override Tag rule for display"
        );

        assert_eq!(
            computed.width,
            Some(300.0),
            "ID rule should have highest specificity and win the width cascade"
        );
    }

    #[test]
    fn compute_root_overrides_direct_tag() {
        let mut dom = Dom::new();
        dom.ensure_tag_registered(DIV_TAG_INDEX);

        let vroot_node = dom.add_element(0, None); // Root node with tag index 0
        let div_node = dom.add_element(DIV_TAG_INDEX, None);

        dom.set_parent(div_node, vroot_node)
            .expect("Failed to set parent");
        dom.set_first_child(vroot_node, Some(div_node))
            .expect("Failed to set first child");

        let mut stylesheet = CSSStyleSheet::new();
        let css = "
            :root { width: 200px; }
            div { width: 100px; height: 50px; }
        ";
        parse_css_into_stylesheet(css, &mut stylesheet);

        let ctx = make_test_ctx(&dom, &stylesheet);
        let style_cache = ctx.compute_styles(vroot_node, None);

        let computed = style_cache
            .get_for_node(div_node)
            .expect("Computed style should exist");

        assert_eq!(
            computed.width,
            Some(200.0),
            "Root rule should override the direct tag rule for width"
        );
        assert_eq!(
            computed.height,
            Some(50.0),
            "Height should be inherited from the direct tag rule"
        );
    }

    #[test]
    fn compute_style_margin_and_padding_cascade() {
        let mut dom = Dom::new();

        let root = dom.add_element(0, None); // Root node with tag index 0
        dom.set_virtual_root(root)
            .expect("Failed to set virtual root");

        let attrs = vec![make_attr("class", "box")].into_boxed_slice();
        dom.ensure_tag_registered(DIV_TAG_INDEX);
        let div_node = dom.add_element(DIV_TAG_INDEX, Some(attrs));

        dom.set_first_child(root, Some(div_node))
            .expect("Failed to set first child");
        dom.set_parent(div_node, root)
            .expect("Failed to set parent");

        let mut stylesheet = CSSStyleSheet::new();
        let css = "
            div {
                margin: 10px 20px;
                padding: 8px;
            }
            .box {
                margin-top: -15px;
                margin-left: 30px;
                padding: 4px 12px;
                padding-bottom: -10px;
            }
        ";
        parse_css_into_stylesheet(css, &mut stylesheet);

        let ctx = make_test_ctx(&dom, &stylesheet);
        let style_cache = ctx.compute_styles(root, None);

        let computed = style_cache
            .get_for_node(div_node)
            .expect("Computed style should exist");

        assert_eq!(
            computed.margin,
            EdgeSizes {
                top: -15.0,
                right: 20.0,
                bottom: 10.0,
                left: 30.0,
            }
        );
        assert_eq!(
            computed.padding,
            EdgeSizes {
                top: 4.0,
                right: 12.0,
                bottom: 0.0,
                left: 12.0,
            }
        );
    }

    #[test]
    fn compute_style_border_cascade_and_effective_widths() {
        let mut dom = Dom::new();
        dom.ensure_tag_registered(DIV_TAG_INDEX);

        let attrs = vec![make_attr("id", "panel"), make_attr("class", "card")].into_boxed_slice();
        let div_node = dom.add_element(DIV_TAG_INDEX, Some(attrs));

        let mut stylesheet = CSSStyleSheet::new();
        let css = "
            div {
                border: 2px solid black;
            }
            .card {
                border-width: 1px 4px;
                border-style: solid none solid solid;
                border-color: red blue;
            }
            div#panel {
                border-top: 6px solid #00ff00;
                border-left-width: 10px;
                border-bottom-color: currentcolor;
            }
        ";
        parse_css_into_stylesheet(css, &mut stylesheet);

        let ctx = make_test_ctx(&dom, &stylesheet);
        let style_cache = ctx.compute_styles(div_node, None);

        let computed = style_cache
            .get_for_node(div_node)
            .expect("Computed style should exist");

        assert_eq!(
            computed.border.top,
            BorderSide {
                width: 6.0,
                style: BorderStyle::Solid,
                color: SpecifiedColor::Color(Color::new(0, 255, 0, 255)),
            }
        );
        assert_eq!(
            computed.border.right,
            BorderSide {
                width: 4.0,
                style: BorderStyle::None,
                color: SpecifiedColor::Color(Color::new(0, 0, 255, 255)),
            }
        );
        assert_eq!(
            computed.border.bottom,
            BorderSide {
                width: 1.0,
                style: BorderStyle::Solid,
                color: SpecifiedColor::CurrentColor,
            }
        );
        assert_eq!(
            computed.border.left,
            BorderSide {
                width: 10.0,
                style: BorderStyle::Solid,
                color: SpecifiedColor::Color(Color::new(0, 0, 255, 255)),
            }
        );

        // Right border has style `none`, so its effective layout width must be 0.0
        assert_eq!(
            computed.border.widths(),
            EdgeSizes {
                top: 6.0,
                right: 0.0,
                bottom: 1.0,
                left: 10.0,
            }
        );
    }
}
