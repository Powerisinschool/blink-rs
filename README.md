<div align="center">

# Blink(e)rs

**An experimental web rendering engine in Rust, focused on the DOM → style → layout pipeline.**

<p>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="images/mdr/rust-dark-536849d6.svg" />
    <source media="(prefers-color-scheme: light)" srcset="images/mdr/rust-light-73469f47.svg" />
    <img alt="Rust" src="images/mdr/rust-dark-536849d6.svg" />
  </picture>
  <a href="https://github.com/Powerisinschool/blink-rs/actions">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="images/mdr/ci-status-dark-446261f2.svg" />
      <source media="(prefers-color-scheme: light)" srcset="images/mdr/ci-status-light-bdd48e91.svg" />
      <img alt="CI Status" src="images/mdr/ci-status-dark-446261f2.svg" />
    </picture>
  </a>
  <a href="https://github.com/Powerisinschool/blink-rs/blob/main/LICENSE">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="images/mdr/license-dark-0c6920aa.svg" />
      <source media="(prefers-color-scheme: light)" srcset="images/mdr/license-light-ab7bbbd8.svg" />
      <img alt="License" src="images/mdr/license-dark-0c6920aa.svg" />
    </picture>
  </a>
  <a href="https://github.com/Powerisinschool/blink-rs">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="images/mdr/repository-dark-84e77b74.svg" />
      <source media="(prefers-color-scheme: light)" srcset="images/mdr/repository-light-ebcb7185.svg" />
      <img alt="Repository" src="images/mdr/repository-dark-84e77b74.svg" />
    </picture>
  </a>
</p>

</div>

---

Blink(e)rs takes the single-threaded, constraint-driven layout model of Chromium's LayoutNG as its reference design and rebuilds it around a flat, arena-allocated DOM.

> **Status: pre-alpha, Phases 1, 1.5 and 2 complete; Phase 3 in progress (proof of concept).** The engine supports block and inline layout with the CSS box model (margin, padding and border), basic text measurement, whitespace collapsing, text fragments, line breaking and wrapping, and basic glyph rasterization. It renders to PNG with painted borders, and to SVG. Full text shaping and most CSS features remain unimplemented. See [Current limitations](#current-limitations) and the [Roadmap](#roadmap).
>
> This is an independent project. It is not affiliated with Google or the Chromium project; Blink and LayoutNG are used as architectural references only.

![Phase 3 output: standard render for assets/test.html](docs/phase3-output-2.png)

*Standard render of [`assets/test.html`](assets/test.html) and [`assets/test.css`](assets/test.css). Run with `DEBUG_WIREFRAMES=1` to overlay fragment outlines.*

---

### Goals

- Build the layout and DOM core of a browser engine, not everything around it. Commodity pieces (HTML tokenization/tree construction via `html5ever`, planned V8 and Skia integration) are reused rather than rewritten.
- Use Rust's ownership model to design the tree structures instead of fighting it: no raw-pointer trees, no `Rc<RefCell<_>>` graphs.
- Stay close enough to LayoutNG's concepts (constraint spaces in, fragments out) that its public design documents remain a useful guide.

---

### Pipeline

```
 HTML string ──► blink_html ──► Dom (arena) ───────────┐                 ┌─────────► blink_svg ──► output.svg
                (html5ever)                            │                 │
                                                       ▼                 │
 CSS string  ──► blink_css  ──► CSSStyleSheet ──► blink_layout ──► FragmentArena ──► blink_render ──► output.png
                                                 (style + layout)   + StyleCache
```

---

### Workspace

| Crate          | Responsibility                                                                     |
|----------------|------------------------------------------------------------------------------------|
| `blink_dom`    | Arena-allocated DOM tree, tag table, attribute storage                             |
| `blink_html`   | HTML parsing into the arena DOM using `html5ever`                                  |
| `blink_css`    | CSS tokenizer/parser and the `CSSStyleSheet`/`CSSStyleRule` model                  |
| `blink_layout` | Selector matching, cascade, `StyleCache`, `ConstraintSpace`, layout, fragment tree |
| `blink_render` | Turns the fragment tree into pixels, including border painting                     |
| `blink_svg`    | Maps layout fragments to SVG `<rect>` and `<text>` elements                        |
| `blink_shell`  | Executable that wires the crates together                                          |
| `blink_core`   | Shared primitives, notably the typed `Id<T>` handle and `Generation`               |
| `xtask`        | Developer automation (planned)                                                     |

---

### Design

#### Arena DOM (`blink_dom`)

- Nodes live in a single `Vec<DomNode>` and are addressed by `DomNodeId`, a typed, 1-based, non-zero `u32` handle. `Option<DomNodeId>` is therefore 4 (four) bytes.
- Tree structure uses intrusive links: each node stores `parent` and `next_sibling`, and elements store `first_child`. There is no per-node `Vec<Child>`.
- `NodeKind` is `Element`, `Text` or `EmptyLeaf` (`<br>`, `<hr>`).
- Tag names are `u8` indices. Low indices address a sorted static table of HTML tags: O (log n) to look up by name, O
  (1) to get the name back. Elements outside that table (custom elements and other unknown names) are interned per `Dom`
  by `Dom::intern_custom_tag`, so each distinct name gets one index no matter how many elements use it. One document can
  hold about 140 distinct custom names (`MAX_CUSTOM_TAGS`); any further new name is treated as `div`.
- Attributes are stored out of line and referenced from element nodes, so text nodes and attribute-less elements pay nothing for them.
- Nodes are stored in a `Vec<DomNode>`; attributes and character data are stored out-of-line in separate typed `SlotStore`s.

#### Style (`blink_layout::style`)

- Split into `cascade`, `context`, `custom_properties`, `matching` and `types` modules.
- Selectors: type, `#id`, `.class`, compound selectors, the descendant combinator, `:root`, and `:nth-child(<integer>)`.
- Cascade: matching rules are ordered by specificity, with source order breaking ties.
- Supported properties:
  - `display` (`block`, `inline`, `inline-block`, `none`)
  - `width` and `height` (`px`), which set the content box
  - `margin`, `padding` and their per-side longhands, with 1–4 value expansion. Margins may be negative; padding is clamped to 0.
  - `color` supports hex, CSS 2.1 named colors, `transparent`, and `currentcolor`. Parsing for `rgb()` and `hsl()` is
    pending.
  - `border`, `border-width`, `border-style`, `border-color` and their per-side longhands. Widths are clamped to 0. Styles: `none`, `hidden`, `solid`. Colors: hex (3, 6 or 8 digits), the CSS 2.1 named colors, `transparent`, `currentcolor`.
- Each node's computed style is computed once and stored in a shared `StyleCache`. Entries are checked against the node's generation, so they stay valid as the DOM changes. Fragments refer to their style by `ComputedStyleId` rather than owning a copy.
- A small built-in user-agent default maps tags to a default `display` (for example `div` → block, `head` → none).

#### Layout (`blink_layout::layout`)

- Layout state lives in a `LayoutContext<M: TextMeasurer>`, which borrows the DOM, the `StyleCache` (filled beforehand
  by `StyleContext::compute_styles`) and the text measurer. `build_layout_tree` and `layout_node` are methods on it.
- Layout is a recursive pass over the DOM. For each node it looks up the computed style, prunes `display: none`, resolves size from the parent's `ConstraintSpace`, lays out children, then resolves any auto height.
- Box model: each fragment's rect is its border box. Children are placed inside the parent's padding and border. `width`/`height` size the content box.
- Block children stack vertically, separated by their top and bottom margins. Inline children flow left to right on a line whose height is the tallest child; inline-block margins are counted when lines are measured and broken. Auto-width blocks take the available width; auto-width inline boxes shrink-wrap their content.
- Inline layout is split into `collect`, `prepare`, `line_breaker` and `atomic` stages under `layout/inline/`.
- Output is a `FragmentArena`: a flat `Vec<LayoutFragment>` with `first_child`/`next_sibling` links, mirroring the DOM's topology. The arena stores fragments and their structural relationships.
- Fragments are constructed with parent-relative coordinates. Absolute coordinates are resolved during fragment traversal, not by modifying the layout tree.
- Fragment geometry and tree relationships are immutable after construction.
- Unsupported `display` declarations are ignored.
- Custom elements resolve through `Dom::tag_name` and `Dom::node_tag_name`, so they match type selectors by their own
  name and get the `inline` user-agent default. The free function `get_tag_name` and `DomNode::get_tag_name` only know
  built-in tags and report custom elements as `div`.

#### Rendering (`blink_render`)

- Basic glyph rasterization and fragment rendering are supported.
- Text uses the fragment's computed `color`. Borders are filled per side, resolving `currentcolor` against the box's
  computed `color` at paint time.
- Fragment wireframes are drawn only when `DEBUG_WIREFRAMES` is set.
- `render_to_png_with_options` takes the fragment arena, the `StyleCache`, the output size and path, and a `RenderOptions` value (font, font size, debug wireframes).

---

### Current limitations

Known gaps, many of which are good places to start contributing (see [CONTRIBUTING.md](CONTRIBUTING.md)):

- Full-text shaping, kerning, and ligatures are not implemented.
- Text wraps at supported whitespace boundaries; comprehensive Unicode line breaking and hyphenation are not implemented.
- The inline formatting model is still incomplete.
- Glyphs are rasterized individually rather than through a full text-shaping pipeline.
- No margin collapsing: adjacent vertical margins add together.
- No `box-sizing`; `width` and `height` always set the content box.
- No `auto` margins.
- Only `px` lengths are parsed (no percentages, `em`, etc.).
- Only `none`, `hidden` and `solid` borders. Other styles (`dashed`, `dotted`, `double`) make the whole declaration invalid.
- No `position`, floats, or flexbox.
- `color` inherits implicitly and defaults to opaque black. Other supported regular properties require explicit
  `inherit` to take their parent's value.
- No child, sibling or attribute selectors, no pseudo-classes other than `:root` and `:nth-child(<integer>)`, no
  `!important`.
- `var()` resolves against a `CustomPropTable` that the caller must build with `CustomPropTable::build`. The engine does
  not yet support `@property` or `@custom-media`.

---

### Retrieving the source code

```sh
git clone https://github.com/Powerisinschool/blink-rs.git
cd blink-rs
```

### Building and running

```sh
cargo build --workspace
cargo run -p blink_shell                     # lays out assets/test.html with assets/test.css and writes a 900×750 output.png
DEBUG_WIREFRAMES=1 cargo run -p blink_shell  # same, with fragment outlines
```

---

### Testing

```sh
cargo test --workspace                          # default DOM layout
```

Previously, the `dense-core` feature was used to test the alternative DOM storage layout. It is now the default and has been mostly removed from the codebase. The remaining `dense-core` feature flag is retained but serves as an inert compatibility flag and can be, thus, ignored. For potential future testing of this feature, it can be run with:

```sh
cargo test --workspace --features blink_dom/dense-core
```

Unit tests cover selector matching, specificity, descendant chains, length parsing, custom-element tag interning, and
attribute lookup across text and `<br>` nodes.

The golden layout tests cover seven fixtures. The geometry fixtures are `basic`, `inline_wrapping`,
`mixed_block_inline`, `nested_inline`, `display_none`, and `box_model`.
The paint-aware `text_color` fixture also records text colors and resolved border colors as `#rrggbbaa`. Border colors
are listed in top, right, bottom, left order on boxes with a nonzero border width.

Run the fixtures with:

```sh
cargo test -p blink_layout --test golden_layout
```

Review and commit any intentional changes to the expected dumps in `crates/blink_layout/tests/fixtures/`. Regenerate the
dumps with:

```sh
BLESS=1 cargo test -p blink_layout --test golden_layout
```

---

### Roadmap

#### Phase 1: Linear static pipeline (complete)

- [x] HTML parser producing an arena DOM
- [x] Selector matching and specificity-based cascade
- [x] Block and inline-block box layout with `display: none` pruning
- [x] Fragment tree rendered to an image

#### Phase 1.5: Text and inline flow (complete)

- [x] Merge adjacent text nodes in the tree builder
- [x] Whitespace collapsing and text fragments
- [x] Line breaking and wrapping
- [x] Rename the current `Inline` to `InlineBlock`; introduce true inline layout
- [x] Golden tests for all fixtures in `crates/blink_layout/tests/fixtures/`

#### Phase 2: Serialization & Alternate Render Targets (complete)

- [x] Create `blink_svg` crate to map layout fragments to declarative SVG `<rect>` and `<text>` elements.
- [ ] ~~Create a `blink_figma` crate to serialize fragments into Figma's JSON schema (absolute positioning).~~
- [x] Abstract a standard `Renderer` or `Backend` trait to decouple the FragmentArena from `blink_render`.
- [ ] ~~Experimental: Map CSS constraints directly to Figma Auto Layout properties.~~

#### Phase 3: Static website rendering (in progress)

**Target:** Render a small, ordinary, static HTML/CSS website from a local directory to PNG or SVG. The target page
should include semantic sections, navigation, headings, paragraphs, cards, images and a footer. JavaScript, HTTP
networking and browser chrome are not required for this milestone.

**Architecture (complete)**

- [x] Immutable `ConstraintSpace` passed down the layout tree
- [x] Immutable physical fragment tree
- [x] Box model: margin, padding and border
- [x] Dedicated pre-layout style computation with a shared `StyleCache`
- [x] Custom property interning, inheritance and `var()` resolution with fallbacks and cycle detection
- [x] Basic block and inline formatting, whitespace collapsing, line breaking and wrapping
- [x] PNG and SVG rendering backends

**Typography and painting**

- [x] **Inherited text color:** carry the active computed style through inline collection and text fragments; support
  inherited `color` and resolve `currentcolor` when painting borders.
- [ ] **PR #26 — Font metrics and typography:** make `font-size` and `line-height` affect both text measurement and
  painting; introduce the foundation for font-family selection.
- [ ] **PR #27 — Background painting:** add `background-color` and a defined paint order so backgrounds are painted
  before borders and descendants.
- [ ] **PR #28 — User-agent defaults:** provide sensible default display and spacing for common semantic HTML elements.

**Document stylesheets and CSS coverage**

- [ ] Apply declarations from `style=""` attributes and `<style>` elements.
- [ ] Load local `<link rel="stylesheet">` resources, resolving paths relative to the HTML document.
- [ ] Expand selector support: universal selector, child combinator, attribute selectors, and common structural
  pseudo-classes, including `odd`, `even` and `an+b` forms of `:nth-child()`.

**Layout and replaced elements**

- [ ] Introduce a CSS length/value model for `px`, percentages, `em`, `rem` and `auto`, with resolution against the
  appropriate containing block and font size.
- [ ] Add `box-sizing`, min/max dimensions and auto margins.
- [ ] Implement basic flexbox: direction, wrapping, gap, alignment, and flex grow/shrink/basis.
- [ ] Add replaced-element layout, starting with `<img>`, intrinsic dimensions and aspect ratios; begin with local image
  resources.
- [ ] Add basic overflow and positioning support.

**Generated content and rendering quality**

- [ ] Implement `::before` and `::after` as generated layout content, not synthetic DOM nodes. Start with string-valued
  `content` and inline text.
- [ ] Add a realistic `examples/basic-site/` fixture and regression coverage for its geometry and rendered output.
- [ ] Improve text shaping, glyph runs, kerning, ligatures, font fallback, baselines and Unicode line breaking.
- [ ] Expand painting with clipping, opacity, rounded corners and richer background support.

#### Phase 4: Reactive document and runtime

- [ ] DOM mutation APIs and a document lifecycle for style, layout and paint updates
- [ ] Invalidation manager connecting DOM changes to restyle, relayout and repaint
- [ ] Incremental style and layout recalculation with caching at appropriate invalidation boundaries
- [ ] Hit testing and basic input/event dispatch
- [ ] Bindings between V8 objects and arena DOM nodes
- [ ] Single-threaded event loop for script execution, timers, input and rendering updates

#### Phase 5: Browser infrastructure

- [ ] URL parsing, resolution and document navigation
- [ ] Resource loading for stylesheets, images, fonts and other document resources
- [ ] HTTP (S) networking, redirects, caching and resource lifecycle management
- [ ] Origin model and essential web security boundaries, including same-origin restrictions
- [ ] Browser-facing shell for opening documents and navigating between them

Incremental layout, JavaScript execution and network loading are intentionally later milestones. The immediate priority is a reliable static rendering pipeline that can handle a representative basic website before the project grows into a reactive browser.
---

### Contributing

Contributions are welcome, especially on the items in [Current limitations](#current-limitations). Read [CONTRIBUTING.md](CONTRIBUTING.md) first.

### License

Blink(e)rs is released under the [MIT License](LICENSE).
