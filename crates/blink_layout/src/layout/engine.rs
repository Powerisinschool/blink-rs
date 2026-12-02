use super::fragment::{FragmentArena, FragmentKind, LayoutFragment, LayoutFragmentId};
use super::inline::layout_inline_run;
use super::space::ConstraintSpace;
use super::text::TextMeasurer;
use crate::geom::{PhysicalOffset, PhysicalRect, PhysicalSize};
use crate::style::{DisplayOutside, EdgeSizes, StyleCache};
use blink_dom::{Dom, DomNodeId};

pub struct LayoutContext<'a, M: TextMeasurer + ?Sized> {
    pub dom: &'a Dom,
    pub style_cache: &'a StyleCache,
    pub text_measurer: &'a M,
}

impl<'a, M: TextMeasurer + ?Sized> LayoutContext<'a, M> {
    pub fn build_layout_tree(&mut self, initial_space: ConstraintSpace) -> FragmentArena {
        let mut arena = FragmentArena::new();

        // let bounding_rect = PhysicalRect::new(
        //     PhysicalOffset::default(),
        //     PhysicalSize::new(
        //         initial_space.available_width(),
        //         initial_space.available_height(),
        //     ),
        // );
        // let virtual_root_fragment = LayoutFragment::new(
        //     Some(virtual_root_id),
        //     bounding_rect,
        //     None, // No ComputedStyle for the virtual root
        //     FragmentKind::Box,
        // );
        //
        // arena.add_fragment(virtual_root_fragment);

        let Some(root_id) = self.dom.document_element_id() else {
            return arena;
        };

        let root_fragment_id =
            if let Some(fragment) = self.layout_node(root_id, initial_space, &mut arena) {
                let margin = fragment
                    .style_id()
                    .and_then(|style_id| self.style_cache.get(style_id))
                    .map(|s| s.margin)
                    .unwrap_or_default();
                let origin = PhysicalOffset::new(margin.left, margin.top);
                Some(arena.add_fragment(fragment.with_origin(origin)))
            } else {
                None
            };
        arena.set_root(root_fragment_id);

        arena
    }

    pub(crate) fn layout_node(
        &mut self,
        node_id: DomNodeId,
        space: ConstraintSpace,
        arena: &mut FragmentArena,
    ) -> Option<LayoutFragment> {
        if self
            .dom
            .get_node(node_id)
            .is_some_and(|node| node.is_text())
        {
            return None;
        }

        let (computed_style_id, width, height, edges, margin, is_inline_level) = {
            let (id, style) = self.style_cache.get_entry_for_node(node_id)?;

            if style.display.is_none() {
                return None;
            }

            (
                id,
                style.width,
                style.height,
                style.border.widths() + style.padding,
                style.margin,
                style.display.outside() == Some(DisplayOutside::Inline),
            )
        };

        let child_available_width = match width {
            Some(w) => w.max(0.0),
            None => (space.available_width() - margin.horizontal() - edges.horizontal()).max(0.0),
        };
        let child_available_height = match height {
            Some(h) => h.max(0.0),
            None => (space.available_height() - margin.vertical() - edges.vertical()).max(0.0),
        };

        let child_space = ConstraintSpace::new(child_available_width, child_available_height);
        let content_origin = PhysicalOffset::new(edges.left, edges.top);

        let (first_child_id, total_child_height, max_line_width) =
            self.layout_flow_children(node_id, &child_space, content_origin, arena);

        let content_width = match width {
            Some(w) => w.max(0.0),
            None if is_inline_level => max_line_width,
            None => child_available_width,
        };
        let content_height = match height {
            Some(h) => h.max(0.0),
            None => total_child_height,
        };

        let border_box_size = PhysicalSize::new(
            content_width + edges.horizontal(),
            content_height + edges.vertical(),
        );

        let bounding_rect = PhysicalRect::new(PhysicalOffset::default(), border_box_size);
        Some(
            LayoutFragment::new(
                Some(node_id),
                bounding_rect,
                Some(computed_style_id),
                FragmentKind::Box,
            )
            .with_first_child(first_child_id),
        )
    }

    fn layout_flow_children(
        &mut self,
        node_id: DomNodeId,
        child_space: &ConstraintSpace,
        content_origin: PhysicalOffset,
        arena: &mut FragmentArena,
    ) -> (Option<LayoutFragmentId>, f32, f32) {
        let mut current_y_cursor = 0.0;
        let mut max_line_width: f32 = 0.0;
        let mut child_fragments: Vec<LayoutFragment> = Vec::new();
        let mut inline_run: Vec<DomNodeId> = Vec::new();

        let mut current_dom_child = self.dom.get_first_child(node_id);

        while let Some(dom_child) = current_dom_child {
            let (child_margin, is_child_inline_level) = {
                let node = self
                    .dom
                    .get_node(dom_child)
                    .expect("Invariant violation: DOM node should exist");
                if node.is_text() {
                    (EdgeSizes::default(), true)
                } else if !node.is_element() {
                    current_dom_child = self.dom.get_next_sibling(dom_child);
                    continue;
                } else {
                    let style = self
                        .style_cache
                        .get_for_node(dom_child)
                        .expect("Invariant violation: StyleCache should have a style for every element node");

                    if style.display.is_none() {
                        current_dom_child = self.dom.get_next_sibling(dom_child);
                        continue;
                    }

                    (
                        style.margin,
                        style.display.outside() == Some(DisplayOutside::Inline),
                    )
                }
            };

            let is_inline =
                self.dom.get_node(dom_child).unwrap().is_text() || is_child_inline_level;

            if is_inline {
                inline_run.push(dom_child);
            } else {
                if !inline_run.is_empty() {
                    let run_width = layout_inline_run(
                        node_id,
                        &mut inline_run,
                        child_space.available_width(),
                        content_origin,
                        &mut current_y_cursor,
                        self,
                        arena,
                        &mut child_fragments,
                    );
                    max_line_width = max_line_width.max(run_width);
                }

                if let Some(block_fragment) = self.layout_node(dom_child, *child_space, arena) {
                    current_y_cursor += child_margin.top;

                    let new_origin = PhysicalOffset::new(
                        content_origin.x + child_margin.left,
                        content_origin.y + current_y_cursor,
                    );
                    let outer_width = block_fragment.width() + child_margin.horizontal();
                    let height = block_fragment.height();

                    child_fragments.push(block_fragment.with_origin(new_origin));
                    current_y_cursor += height + child_margin.bottom;
                    max_line_width = max_line_width.max(outer_width);
                }
            }

            current_dom_child = self.dom.get_next_sibling(dom_child);
        }

        if !inline_run.is_empty() {
            let run_width = layout_inline_run(
                node_id,
                &mut inline_run,
                child_space.available_width(),
                content_origin,
                &mut current_y_cursor,
                self,
                arena,
                &mut child_fragments,
            );

            max_line_width = max_line_width.max(run_width);
        }

        let mut first_child_fragment_id: Option<LayoutFragmentId> = None;
        for fragment in child_fragments.into_iter().rev() {
            let id = arena.add_fragment(fragment.with_next_sibling(first_child_fragment_id));
            first_child_fragment_id = Some(id);
        }

        (first_child_fragment_id, current_y_cursor, max_line_width)
    }
}

#[cfg(test)]
mod tests {
    use super::super::text::FixedWidth;
    use super::*;
    use crate::style::custom_properties::{CustomPropTable, PropInterner};
    use blink_css::CSSStyleSheet;
    use blink_css::parse_css_into_stylesheet;
    use blink_dom::get_tag_index;

    fn test_canvas_space() -> ConstraintSpace {
        ConstraintSpace::new(800.0, 600.0)
    }

    fn make_test_ctx<'a>(
        dom: &'a Dom,
        stylesheet: &'a CSSStyleSheet,
    ) -> crate::style::context::StyleContext<'a> {
        // Lazy helper to leak the table and interner so we don't have to manage lifetimes in the test
        let table = Box::leak(Box::new(CustomPropTable::new()));
        let interner = Box::leak(Box::new(PropInterner::new()));
        crate::style::context::StyleContext::new(dom, stylesheet, table, interner)
    }

    #[test]
    fn inline_element_without_explicit_width_shrink_wraps_children() {
        let mut dom = Dom::new();

        let root = dom.add_element(0, None);
        dom.set_virtual_root(root)
            .expect("Failed to set virtual root");

        let parent = dom.add_element(get_tag_index("div"), None);
        let child = dom.add_element(get_tag_index("span"), None);

        dom.set_parent(child, parent).expect("Failed to set parent");
        dom.set_first_child(parent, Some(child))
            .expect("Failed to set first child of parent");

        dom.set_parent(parent, root)
            .expect("Failed to set root as parent");
        dom.set_first_child(root, Some(parent))
            .expect("Failed to set first child of root");

        let mut stylesheet = CSSStyleSheet::new();
        parse_css_into_stylesheet(
            r#"
                div { display: inline-block; }
                span { display: inline-block; width: 40px; height: 10px; }
            "#,
            &mut stylesheet,
        );

        let space = test_canvas_space();

        let ctx = make_test_ctx(&dom, &stylesheet);
        let style_cache = ctx.compute_styles(root, None);

        let mut ctx = LayoutContext {
            dom: &dom,
            style_cache: &style_cache,
            text_measurer: &FixedWidth {},
        };

        let arena = ctx.build_layout_tree(space);

        let parent_fragment = arena
            .get_fragment_by_dom_node(parent)
            .expect("Expected parent fragment");

        assert_eq!(
            parent_fragment.width(),
            40.0,
            "Inline element should shrink-wrap its child's width"
        );
    }

    #[test]
    fn test_line_wraps() {
        let mut dom = Dom::new();

        let root = dom.add_element(0, None);
        dom.set_virtual_root(root)
            .expect("Failed to set virtual root");

        let parent = dom.add_element(get_tag_index("div"), None);
        dom.set_parent(parent, root).expect("Failed to set parent");
        dom.set_first_child(root, Some(parent))
            .expect("Failed to set first child of root");

        let child1 = dom.add_element(get_tag_index("span"), None);
        let child2 = dom.add_element(get_tag_index("span"), None);
        let child3 = dom.add_element(get_tag_index("span"), None);

        dom.set_parent(child1, parent)
            .expect("Failed to set parent");
        dom.set_parent(child2, parent)
            .expect("Failed to set parent");
        dom.set_parent(child3, parent)
            .expect("Failed to set parent");

        dom.set_first_child(parent, Some(child1))
            .expect("Failed to set first child");
        dom.set_next_sibling(child1, Some(child2))
            .expect("Failed to set next sibling");
        dom.set_next_sibling(child2, Some(child3))
            .expect("Failed to set next sibling");

        let mut stylesheet = CSSStyleSheet::new();
        parse_css_into_stylesheet(
            r#"
                div { display: block; width: 100px; }
                span { display: inline-block; width: 40px; height: 20px; }
            "#,
            &mut stylesheet,
        );

        let space = test_canvas_space();

        let ctx = make_test_ctx(&dom, &stylesheet);
        let style_cache = ctx.compute_styles(root, None);

        let mut ctx = LayoutContext {
            dom: &dom,
            style_cache: &style_cache,
            text_measurer: &FixedWidth {},
        };

        let arena = ctx.build_layout_tree(space);

        let child1_fragment = arena
            .get_fragment_by_dom_node(child1)
            .expect("Expected child1 fragment");

        assert_eq!(
            *child1_fragment.origin(),
            PhysicalOffset::new(0.0, 0.0),
            "Inline element should shrink-wrap its child's width"
        );

        let child2_fragment = arena
            .get_fragment_by_dom_node(child2)
            .expect("Expected child2 fragment");

        assert_eq!(
            *child2_fragment.origin(),
            PhysicalOffset::new(40.0, 0.0),
            "Inline element should shrink-wrap its child's width"
        );

        let child3_fragment = arena
            .get_fragment_by_dom_node(child3)
            .expect("Expected child3 fragment");

        assert_eq!(
            *child3_fragment.origin(),
            PhysicalOffset::new(0.0, 0.0),
            "Inline element should shrink-wrap its child's width"
        );

        let parent_fragment = arena
            .get_fragment_by_dom_node(parent)
            .expect("Expected parent fragment");

        assert_eq!(
            parent_fragment.height(),
            40.0,
            "Inline element should shrink-wrap its child's width"
        );
    }
}
