//! The tools of the studios (Vector, Layout, Pixel) and the groups that share one button of the
//! tools column: what each is called, its icon and key, the options it keeps,
//! and the geometry helpers the canvas work uses (hit testing, resizing, snapping, cutting paths,
//! smoothing freehand lines). What the tools do on the canvas is in `interact.rs`.

use crate::app::{DocTab, Persona};
use crate::model::*;
use crate::raster::SelOp;
use eframe::egui::{self, Pos2, Rect, Vec2};
use kurbo::{Affine, BezPath, ParamCurve, ParamCurveNearest, Point, Shape as _};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Tool {
    Move,
    Node,
    Hand,
    Zoom,
    Eyedropper,
    Pen,
    Pencil,
    VBrush,
    Rect,
    Ellipse,
    Polygon,
    Star,
    /// The Shape tool's other shapes (triangle, arrow, heart, spiral...).
    Shape(ShapeKind),
    Line,
    ArtText,
    FrameText,
    Gradient,
    Fill,
    /// Cuts a path where it is clicked (in the same "Cortar" group as Crop in every studio).
    Knife,
    RectFrame,
    EllipseFrame,
    MarqueeRect,
    MarqueeEllipse,
    Lasso,
    PolyLasso,
    Wand,
    Crop,
    Brush,
    PixelPencil,
    Eraser,
    Bucket,
    Clone,
    Blur,
    Sharpen,
    Smudge,
    Dodge,
    Burn,
    Sponge,
    /// Rectangle and ellipse by three points: a base at any angle, then the height.
    Rect3,
    Ellipse3,
    /// Board's cells: chooses them (a drag, several) and types into them (a double click).
    Cell,
    /// Pack: a click makes a package of the chosen kind (or chooses one).
    Pack,
    /// Stitch: a click makes the object under it embroidery (a picture is digitized).
    Stitch,
    /// A calligraphic line (pen with a nib).
    Calligraphic,
    /// Mesh fill: a grid of colours on the object.
    Mesh,
    /// Outline: applies the outline settings to an object.
    Outline,
    Transparency,
    Shadow,
    Extrude,
    Envelope,
    Perspective,
    /// Pages: choose, resize by their edges, add, delete, rotate, reorder.
    PageTool,
    /// Healing brush and solarizing brush (pixels).
    Heal,
    Solarize,
    /// Trace: picks the picture to vectorize, its background colour and the preview's divider.
    Trace,
    /// Graph: makes diagrams and works on their nodes (choose, type, add, move, fold).
    Diagram,
    /// Graph: links two nodes of a diagram (flows, networks, cross links).
    GraphLink,
    /// Chart: makes charts (a click or a drag) and picks a chart's series and values.
    Chart,
    /// Rubs out parts of vector objects along a drag (a vector eraser), in the Cut group.
    VEraser,
    /// Silueta: concentric outlines inside or outside an object (a contour), in the Cut group.
    Contour,
    /// Mezclar: a live blend dragged from one object to another, in the Cut group.
    Blend,
    /// Objetos en trazado: copies of the chosen objects laid live along a path, in the Cut group.
    OnPath,
    /// Cotas: dimension lines that measure (and follow) what they measure.
    Dimension,
    /// Medir: a line dragged between two points shows their distance and angle as it moves.
    Measure,
    /// Code: a barcode or 2D code where clicked (or the one clicked chosen).
    Code,
    /// Math: a formula where clicked (or the one clicked chosen).
    Formula,
    /// Deck: the views of a presentation, drawn and chosen on the Lienzo.
    Deck,
    /// Generador de formas: the regions the chosen shapes' outlines make, joined or taken away
    /// with a click or a drag (in the Dibujo group, after Línea).
    ShapeBuilder,
}

pub struct ToolInfo {
    pub name: &'static str,
    pub icon: &'static str,
    pub key: char,
}

/// Each tool's name, icon and key. One action keeps one icon in every studio (the Cut group shows
/// the same crop and knife icons in Vector, Layout and Pixel), and no icon stands for two things.
/// The tools bar's icons are solid silhouettes of one family (assets/icons/tool-*.svg, drawn on
/// an 18-unit grid so they are sharp at the bar's 18 points; the shapes' are made from the shape).
pub fn info(t: Tool) -> ToolInfo {
    let i = |name, icon, key| ToolInfo { name, icon, key };
    match t {
        Tool::Move => i("Selección", "tool-select", 'V'),
        // Not a button of its own: the Selection tool's node editing (a double click on a shape).
        Tool::Node => i("Selección · nodos", "spline-pointer", ' '),
        Tool::Hand => i("Mano", "tool-hand", 'H'),
        Tool::Zoom => i("Zoom", "tool-zoom", 'Z'),
        Tool::Eyedropper => i("Cuentagotas", "tool-eyedropper", 'I'),
        Tool::Pen => i("Pluma", "tool-pen", 'P'),
        Tool::Pencil => i("Lápiz", "tool-pencil", 'N'),
        Tool::VBrush => i("Pincel vectorial", "paintbrush", 'B'),
        Tool::Rect => i("Rectángulo", "tool-rect", 'M'),
        Tool::Ellipse => i("Elipse", "tool-ellipse", 'L'),
        Tool::Polygon => i("Polígono", "tool-polygon", 'U'),
        Tool::Star => i("Estrella", "tool-star", 'U'),
        Tool::Shape(k) => i(k.name(), crate::icons::tool_shape_icon(k), 'U'),
        Tool::Line => i("Línea", "tool-line", '\\'),
        // One Text tool: a click and typing make artistic text, a drag makes a text frame for
        // paragraphs.
        Tool::ArtText => i("Texto", "tool-text", 'T'),
        Tool::FrameText => i("Marco de texto", "text-cursor-input", 'T'),
        Tool::Gradient => i("Relleno", "tool-fill", 'G'),
        Tool::Fill => i("Aplicar relleno", "paint-bucket", 'K'),
        Tool::Knife => i("Cuchilla", "tool-knife", 'C'),
        Tool::RectFrame => i("Marco rectangular de imagen", "frame", 'F'),
        Tool::EllipseFrame => i("Marco elíptico de imagen", "circle-dot", 'F'),
        Tool::MarqueeRect => i("Marco rectangular (selección)", "tool-marquee-rect", 'M'),
        Tool::MarqueeEllipse => i("Marco elíptico (selección)", "tool-marquee-ellipse", 'M'),
        Tool::Lasso => i("Lazo", "tool-lasso", 'L'),
        Tool::PolyLasso => i("Lazo poligonal", "tool-lasso-poly", 'L'),
        Tool::Wand => i("Varita mágica", "tool-wand", 'W'),
        Tool::Crop => i("Recortar", "tool-crop", 'C'),
        Tool::Brush => i("Pincel", "tool-brush", 'B'),
        Tool::PixelPencil => i("Lápiz de píxeles", "tool-pencil-pixel", 'B'),
        Tool::Eraser => i("Borrador", "tool-eraser", 'E'),
        Tool::Bucket => i("Bote de pintura", "tool-bucket", 'G'),
        Tool::Clone => i("Tampón de clonar", "tool-clone", 'S'),
        Tool::Blur => i("Desenfocar", "tool-blur", 'R'),
        Tool::Sharpen => i("Enfocar", "tool-sharpen", 'R'),
        Tool::Smudge => i("Dedo", "tool-smudge", 'R'),
        Tool::Dodge => i("Sobreexponer", "tool-dodge", 'O'),
        Tool::Burn => i("Subexponer", "tool-burn", 'O'),
        Tool::Sponge => i("Esponja", "tool-sponge", 'O'),
        Tool::Rect3 => i("Rectángulo de 3 puntos", "tool-rect-3pt", 'M'),
        Tool::Ellipse3 => i("Elipse de 3 puntos", "tool-ellipse-3pt", 'L'),
        Tool::Cell => i("Celdas", "tool-cells", 'J'),
        Tool::Pack => i("Envase", "tool-pack", 'K'),
        Tool::Stitch => i("Puntadas", "tool-stitch", 'U'),
        Tool::Calligraphic => i("Línea caligráfica", "calligraphy", 'B'),
        Tool::Mesh => i("Relleno de malla", "mesh", ' '),
        Tool::Outline => i("Trazado", "tool-stroke", 'Q'),
        Tool::Transparency => i("Transparencia", "transparency", ' '),
        Tool::Shadow => i("Sombra", "shadow", ' '),
        Tool::Extrude => i("Extrusión", "extrude", ' '),
        Tool::Envelope => i("Envoltura", "envelope-warp", ' '),
        Tool::Perspective => i("Perspectiva", "perspective", ' '),
        Tool::PageTool => i("Lienzo", "tool-canvas", ' '),
        Tool::Heal => i("Pincel corrector", "tool-heal", 'J'),
        Tool::Solarize => i("Solarizar", "tool-solarize", 'O'),
        Tool::Trace => i("Vectorizar imagen", "tool-trace", 'Y'),
        Tool::Diagram => i("Diagrama", "tool-diagram", 'D'),
        Tool::GraphLink => i("Enlace", "tool-link", 'L'),
        Tool::Chart => i("Gráfico", "tool-chart", 'X'),
        Tool::VEraser => i("Borrador", "tool-eraser-vector", 'E'),
        Tool::Contour => i("Silueta", "tool-contour", ' '),
        Tool::Blend => i("Mezclar", "tool-blend", ' '),
        Tool::OnPath => i("Objetos en trazado", "tool-onpath", ' '),
        Tool::Dimension => i("Cotas", "tool-dimension", ' '),
        Tool::Measure => i("Medir", "tool-measure", ' '),
        Tool::Code => i("Código", "tool-code", 'Q'),
        Tool::Formula => i("Fórmula", "tool-formula", 'F'),
        Tool::Deck => i("Vistas", "tool-deck", ' '),
        Tool::ShapeBuilder => i("Generador de formas", "tool-shape-builder", ' '),
    }
}

/// A button of the tools column: tools that do the same kind of work share it and open from it
/// in a flyout (a tool group).
pub struct Group {
    pub name: &'static str,
    pub tools: &'static [Tool],
}

// 1 — Selection.
// One tool selects and edits: a click picks an object (its box, handles
// and centre point), a double click edits its nodes (Tool::Node, which has no button).
const MOVE: Group = Group { name: "Selección", tools: &[Tool::Move] };
// 2 — Artistic text (tables have their own mode, Board; any shape or text can hold a picture).
const ART_TEXT: Group = Group { name: "Texto", tools: &[Tool::ArtText] };
const CELLS: Group = Group { name: "Celdas", tools: &[Tool::Cell] };
const PACK: Group = Group { name: "Envase", tools: &[Tool::Pack] };
const STITCH: Group = Group { name: "Puntadas", tools: &[Tool::Stitch] };
// 3 — Shapes and lines: «Formas y figuras» (FORMS, by collection), drawing, artistic lines and
// connectors.
const DRAW: Group = Group { name: "Dibujo", tools: &[Tool::Pen, Tool::Pencil, Tool::Line, Tool::ShapeBuilder] };
// Dimension lines (the dimension tools, in one).
const DIMENSION: Group = Group { name: "Cotas", tools: &[Tool::Dimension, Tool::Measure] };
pub const FLOW: &[Tool] = &[
    Tool::Shape(ShapeKind::FlowProcess),
    Tool::Shape(ShapeKind::FlowDecision),
    Tool::Shape(ShapeKind::FlowTerminator),
    Tool::Shape(ShapeKind::FlowData),
    Tool::Shape(ShapeKind::FlowDocument),
    Tool::Shape(ShapeKind::FlowPredefined),
    Tool::Shape(ShapeKind::FlowManualInput),
    Tool::Shape(ShapeKind::FlowPreparation),
    Tool::Shape(ShapeKind::FlowDatabase),
    Tool::Shape(ShapeKind::FlowConnector),
    Tool::Shape(ShapeKind::FlowOffPage),
    Tool::Shape(ShapeKind::FlowDelay),
    Tool::Shape(ShapeKind::FlowManualOp),
    Tool::Shape(ShapeKind::FlowDisplay),
];
// 4 — Fill, outline and the eyedropper (each on its own button). Effects (transparency, shadow,
// extrusion, envelope) have no tool: they're set in the options and edited on the chosen object.
// «Aplicar relleno» was removed (2026-12-08): Relleno keeps all its options, with that tool's icon.
const FILLS: Group = Group { name: "Relleno", tools: &[Tool::Gradient] };
const DECK: Group = Group { name: "Vistas", tools: &[Tool::Deck] };
const OUTLINE: Group = Group { name: "Trazado", tools: &[Tool::Outline] };
const EYEDROPPER: Group = Group { name: "Cuentagotas", tools: &[Tool::Eyedropper] };
// 6 — Pages, and cutting: crop, knife, eraser, silhouette (contour) and blend.
const PAGES: Group = Group { name: "Lienzo", tools: &[Tool::PageTool] };
const CUT: Group = Group { name: "Cortar", tools: &[Tool::Crop, Tool::Knife, Tool::VEraser, Tool::Contour, Tool::Blend, Tool::OnPath] };
// 7 — Pixels (nested as the person asked on 2026-12-26): the marquees with the lassos and the
// magic wand; the brush, pencil and eraser with the paint bucket; blurring, smudging and
// sharpening with the tone tools (dodge, burn, sponge, solarize).
const MARQUEE: Group = Group { name: "Selección de píxeles", tools: &[Tool::MarqueeRect, Tool::MarqueeEllipse, Tool::Lasso, Tool::PolyLasso, Tool::Wand] };
const BRUSH: Group = Group { name: "Pincel", tools: &[Tool::Brush, Tool::PixelPencil, Tool::Eraser, Tool::Bucket] };
// Tampón de clonar and Pincel corrector with the retouching ones nested in them (asked for on
// 2026-12-27): Desenfocar, Dedo, Enfocar, Sobreexponer, Subexponer, Esponja and Solarizar.
const CLONE: Group = Group { name: "Clonar y retocar", tools: &[Tool::Clone, Tool::Heal, Tool::Blur, Tool::Smudge, Tool::Sharpen, Tool::Dodge, Tool::Burn, Tool::Sponge, Tool::Solarize] };
// 8 — View.
// The hand and the zoom on one button.
const VIEW: Group = Group { name: "Mano", tools: &[Tool::Hand, Tool::Zoom] };
// 9 — Trace.
const TRACE: Group = Group { name: "Vectorizar", tools: &[Tool::Trace] };
// 10 — Graph.
const DIAGRAM: Group = Group { name: "Diagrama", tools: &[Tool::Diagram] };
const LINK: Group = Group { name: "Enlace", tools: &[Tool::GraphLink] };
// 11 — Chart.
const CHART: Group = Group { name: "Gráfico", tools: &[Tool::Chart] };
// 12 — Code and Math.
const CODE: Group = Group { name: "Código", tools: &[Tool::Code] };
const FORMULA: Group = Group { name: "Fórmula", tools: &[Tool::Formula] };

/// A collection of «Formas y figuras»: its shapes and symbols, grouped by kind.
pub struct Collection {
    pub name: &'static str,
    pub tools: &'static [Tool],
}

use ShapeKind as K;
pub const COLLECTIONS: &[Collection] = &[
    Collection {
        name: "Básicas",
        tools: &[
            Tool::Rect,
            Tool::Rect3,
            Tool::Ellipse,
            Tool::Ellipse3,
            Tool::Shape(K::Triangle),
            Tool::Shape(K::RightTriangle),
            Tool::Shape(K::Diamond),
            Tool::Shape(K::Parallelogram),
            Tool::Shape(K::Trapezoid),
            Tool::Shape(K::Tear),
            Tool::Shape(K::Leaf),
            Tool::Shape(K::Cross),
            Tool::Shape(K::XMark),
            Tool::Shape(K::Frame),
            Tool::Shape(K::Corner),
            Tool::Shape(K::RoundCorner),
        ],
    },
    Collection {
        name: "Polígonos y estrellas",
        tools: &[Tool::Polygon, Tool::Star, Tool::Shape(K::DoubleStar), Tool::Shape(K::SquareStar), Tool::Shape(K::Burst), Tool::Shape(K::Seal), Tool::Shape(K::Sun), Tool::Shape(K::Flower), Tool::Shape(K::Cog), Tool::Shape(K::Gem), Tool::Shape(K::Spiral)],
    },
    Collection {
        name: "Arcos y círculos",
        tools: &[Tool::Shape(K::Semicircle), Tool::Shape(K::QuarterCircle), Tool::Shape(K::Segment), Tool::Shape(K::Pie), Tool::Shape(K::Arc), Tool::Shape(K::Donut), Tool::Shape(K::Crescent)],
    },
    Collection {
        name: "Flechas",
        tools: &[Tool::Shape(K::Arrow), Tool::Shape(K::DoubleArrow), Tool::Shape(K::Chevron), Tool::Shape(K::HomePlate), Tool::Shape(K::QuadArrow), Tool::Shape(K::CurvedArrow), Tool::Shape(K::UTurnArrow), Tool::Shape(K::CircularArrow)],
    },
    Collection { name: "Bocadillos", tools: &[Tool::Shape(K::Callout), Tool::Shape(K::CalloutRound), Tool::Shape(K::CalloutEllipse), Tool::Shape(K::CalloutCloud), Tool::Shape(K::Cloud)] },
    Collection {
        name: "Símbolos",
        tools: &[Tool::Shape(K::Heart), Tool::Shape(K::Lightning), Tool::Shape(K::Smiley), Tool::Shape(K::Check), Tool::Shape(K::Bookmark), Tool::Shape(K::Tag), Tool::Shape(K::Shield), Tool::Shape(K::Flag), Tool::Shape(K::Pin), Tool::Shape(K::House), Tool::Shape(K::Ribbon), Tool::Shape(K::Cat)],
    },
    Collection { name: "Volumen", tools: &[Tool::Shape(K::Cube), Tool::Shape(K::Cylinder)] },
    Collection { name: "Diagramas de flujo", tools: FLOW },
];

/// The «Formas y figuras» button: every shape of every collection, in order.
pub static FORMS: std::sync::LazyLock<Group> = std::sync::LazyLock::new(|| Group { name: "Formas y figuras", tools: Box::leak(COLLECTIONS.iter().flat_map(|c| c.tools.iter().copied()).collect::<Vec<_>>().into_boxed_slice()) });

/// The collections a button's list shows (only «Formas y figuras» has them).
pub fn collections_of(g: &Group) -> Option<&'static [Collection]> {
    (g.name == FORMS.name).then_some(COLLECTIONS)
}

/// A tool that draws a shape (the «Formas y figuras» tools).
pub fn is_form_tool(t: Tool) -> bool {
    matches!(t, Tool::Rect | Tool::Rect3 | Tool::Ellipse | Tool::Ellipse3 | Tool::Polygon | Tool::Star | Tool::Shape(_))
}

/// The collection a shape tool belongs to.
pub fn collection_of(t: Tool) -> Option<usize> {
    COLLECTIONS.iter().position(|c| c.tools.contains(&t))
}

/// The tool buttons each studio shows, section by section (None separates sections). Draw, Form
/// and Pixel share the same tools in the same places (selection; text and frames; shapes
/// and lines; fill and outline; effects; page and cutting; view); Pixel adds its own (pixel
/// selections, brushes, cloning, retouching, tone and the paint bucket) before the view tools.
pub fn groups_for(p: Persona) -> Vec<Option<&'static Group>> {
    // The order the person set: Selección, Texto, Formas y figuras (with the pen beside it), Relleno,
    // Trazado, Recortar, Cotas, Cuentagotas, Mano (with the zoom), and the Lienzo last.
    let common = |_frames_first: bool| -> Vec<Option<&'static Group>> {
        vec![
            Some(&MOVE),
            None,
            Some(&ART_TEXT),
            None,
            Some(&*FORMS),
            Some(&DRAW),
            None,
            Some(&FILLS),
            Some(&OUTLINE),
            None,
            Some(&CUT),
            Some(&DIMENSION),
            Some(&EYEDROPPER),
        ]
    };
    let view = [None, Some(&VIEW), None, Some(&PAGES)];
    // Every other mode: the selection, its own tools first, then Draw's text, shapes and colour
    // tools in Draw's order (the person asked for them in every mode, 2026-12-16), the view.
    let own = |mine: &[&'static Group]| -> Vec<Option<&'static Group>> {
        let mut v = vec![Some(&MOVE)];
        if !mine.is_empty() {
            v.push(None);
            v.extend(mine.iter().map(|g| Some(*g)));
        }
        v.extend(shared_groups());
        v.extend([None, Some(&VIEW)]);
        v
    };
    // Only the mode's own tools, between the selection and the view (asked for on 2026-12-28 for
    // Graph, Chart, Math, Pack and Trace).
    let only = |mine: &[&'static Group]| -> Vec<Option<&'static Group>> {
        let mut v = vec![Some(&MOVE), None];
        v.extend(mine.iter().map(|g| Some(*g)));
        v.extend([None, Some(&VIEW)]);
        v
    };
    match p {
        Persona::Vector => common(false).into_iter().chain(view).collect(),
        Persona::Layout => common(true).into_iter().chain(view).collect(),
        Persona::Pixel => common(false).into_iter().chain([None, Some(&MARQUEE), Some(&BRUSH), Some(&CLONE)]).chain(view).collect(),
        // Trace: Selección, Vectorizar imagen, and Mano with Zoom.
        Persona::Trace => only(&[&TRACE]),
        // Graph: Selección, Diagrama, Enlace, and Mano with Zoom (whole diagrams chosen with the
        // selection).
        Persona::Graph => only(&[&DIAGRAM, &LINK]),
        // Chart: Selección, Gráfico, and Mano with Zoom.
        Persona::Chart => only(&[&CHART]),
        // Tabla: the cells (whole tables chosen with the selection).
        Persona::Table => own(&[&CELLS]),
        // Pack: Selección, Envase, and Mano with Zoom.
        Persona::Pack => only(&[&PACK]),
        // Stitch: the stitch tool; the shared tools draw what's embroidered.
        Persona::Stitch => own(&[&STITCH]),
        // Code: three buttons only (asked for on 2026-12-26): Selección, Código, and Mano with
        // Zoom.
        Persona::Code => vec![Some(&MOVE), None, Some(&CODE), None, Some(&VIEW)],
        // Math: Selección, Fórmula, and Mano with Zoom.
        Persona::Math => only(&[&FORMULA]),
        Persona::Ai => own(&[]),
        // Font: Draw's own tools, cutting and dimensions included, and the Lienzo (a glyph's
        // advance).
        Persona::Font => common(false).into_iter().chain(view).collect(),
        // Deck: four tools only (asked for on 2026-12-24): Selección, Vistas, and Mano with Zoom.
        Persona::Deck => vec![Some(&MOVE), None, Some(&DECK), None, Some(&VIEW)],
    }
}

/// Draw's text, shapes and colour tools in Draw's order, as the modes with tools of their own
/// have them after those: Texto; Formas y figuras and Dibujo (the line, the pen); Relleno,
/// Trazado and the Cuentagotas.
pub fn shared_groups() -> [Option<&'static Group>; 9] {
    [None, Some(&ART_TEXT), None, Some(&*FORMS), Some(&DRAW), None, Some(&FILLS), Some(&OUTLINE), Some(&EYEDROPPER)]
}

/// One of Draw's text, shapes and colour tools that every mode has (`shared_groups`), or the
/// text frame and the Relleno tool's other ways.
pub fn is_shared_tool(t: Tool) -> bool {
    matches!(t, Tool::FrameText | Tool::Fill | Tool::Mesh) || shared_groups().into_iter().flatten().any(|g| g.tools.contains(&t))
}

/// Every tool a studio has, in the order of its buttons.
pub fn tools_for(p: Persona) -> Vec<Tool> {
    groups_for(p).into_iter().flatten().flat_map(|g| g.tools.iter().copied()).collect()
}

/// The button (group) holding a tool in a studio.
pub fn group_of(p: Persona, t: Tool) -> Option<&'static Group> {
    groups_for(p).into_iter().flatten().find(|g| g.tools.contains(&t))
}

pub fn tool_hint(t: Tool) -> &'static str {
    match t {
        Tool::Move => "Clic elige un objeto; arrástralo para moverlo. Junto a una esquina gira y en el centro de un lado inclina. Doble clic edita sus nodos o su texto. ⇧ añade a la selección y ⌥ duplica al arrastrar.",
        Tool::Node => "Arrastra nodos y manejadores (⇧: en pasos de 5°); ⇧ clic o un recuadro eligen varios. Doble clic en un nodo cambia su tipo y en un tramo añade un nodo; ⌫ lo borra. Doble clic fuera (o Esc) vuelve a la Selección.",
        Tool::Hand => "Arrastra para desplazar la vista. Con cualquier herramienta, mantén la barra espaciadora.",
        Tool::Zoom => "Clic para acercar, ⌥ clic para alejar, arrastra un rectángulo para encuadrar.",
        Tool::Eyedropper => "Clic para tomar un color del documento (⌥ para el trazo o el color secundario).",
        Tool::Pen => "Clic: nodo de esquina. Clic y arrastrar: nodo suavizado; con ⇧ simétrico, con ⌥ cúspide, con ⌘ suavizado. Clic en el primer nodo cierra la curva; ↩ o esc terminan.",
        Tool::Pencil => "Arrastra para dibujar a mano alzada; la curva se suaviza al soltar.",
        Tool::VBrush => "Arrastra para pintar un trazo vectorial con el grosor de la barra contextual.",
        Tool::Rect | Tool::Ellipse | Tool::Polygon | Tool::Star | Tool::Line | Tool::Shape(_) => "Arrastra para dibujar. Mayús mantiene las proporciones, ⌥ dibuja desde el centro. Mantén pulsado el botón «Formas y figuras» para elegir otra.",
        Tool::ArtText => "Clic y escribe: texto artístico. Arrastra: un marco de texto con columnas y párrafos. Clic en el borde de una forma o de una línea: el texto sigue ese trazado. Clic en un texto lo edita.",
        Tool::FrameText => "Arrastra para crear un marco de texto, o haz clic en un texto para editarlo.",
        Tool::Gradient => "Arrastra sobre un objeto para darle un degradado; ⌥ lo hace radial. Arrastra sus extremos para girarlo o estirarlo y sus colores para moverlos; doble clic en su línea añade un color.",
        Tool::Fill => "Clic en un objeto para darle el color de relleno actual.",
        Tool::Knife => "Elige los objetos y arrastra sobre ellos para partirlos en línea recta; con ⌥ pulsada, a mano alzada. Un clic sobre una curva elegida la corta ahí. Sin nada elegido no corta.",
        Tool::RectFrame | Tool::EllipseFrame => "Arrastra para crear un marco de imagen; Archivo › Colocar… lo llena.",
        Tool::MarqueeRect | Tool::MarqueeEllipse => "Arrastra para seleccionar. Mayús añade, ⌥ resta, Mayús+⌥ interseca. Clic fuera deselecciona.",
        Tool::Lasso => "Arrastra alrededor de una zona para seleccionarla.",
        Tool::PolyLasso => "Clic para cada vértice; doble clic o ↩ cierran la selección.",
        Tool::Wand => "Clic para seleccionar los píxeles de color parecido (tolerancia en la barra contextual).",
        Tool::Crop => "Elige los objetos y arrastra el área que quieres conservar; ↩ o «Aplicar» los recortan en un marco, esc cancela. Sin nada elegido no recorta. En Pixel recorta el Lienzo.",
        Tool::Brush | Tool::PixelPencil => "Pinta sobre la capa de píxeles con el color principal. [ y ] cambian el tamaño.",
        Tool::Eraser => "Borra píxeles de la capa activa.",
        Tool::Bucket => "Clic para rellenar los píxeles de color parecido con el color principal.",
        Tool::Clone => "⌥ clic define el origen; después pinta para clonar desde él.",
        Tool::Blur | Tool::Sharpen | Tool::Smudge => "Pinta sobre los píxeles para desenfocar, enfocar o arrastrar el color.",
        Tool::Dodge | Tool::Burn | Tool::Sponge => "Pinta para aclarar, oscurecer o quitar saturación.",
        Tool::Rect3 | Tool::Ellipse3 => "Arrastra la base (en cualquier ángulo), suelta y mueve el puntero para dar la altura; haz clic para terminar.",
        Tool::Pack => "Haz clic en el Lienzo para crear el envase elegido (queda elegido con la herramienta Selección); haz clic en uno para elegirlo.",
        Tool::Stitch => "Haz clic en cualquier objeto (una forma, un texto, un logotipo agrupado) para bordarlo; en una imagen, para digitalizarla.",
        Tool::Cell => "Clic: elige una celda. Arrastrar o ⇧clic: elige varias. Doble clic: escribe en ella (Retorno: la de abajo; Tab: la siguiente; Esc: termina).",
        Tool::Calligraphic => "Arrastra para trazar una línea caligráfica: el grosor cambia con la dirección, como una plumilla.",
        Tool::Mesh => "Haz clic en un objeto para darle un relleno de malla; luego elige un nodo y su color en la paleta.",
        Tool::Outline => "Clic en un objeto para darle el trazado de la paleta. Con grosor variable, arrastra sus puntos sobre la línea; ⌥ clic añade uno y doble clic lo quita.",
        Tool::Transparency => "Arrastra sobre un objeto para que se desvanezca en esa dirección; ⌥ lo hace radial. La paleta da transparencia uniforme.",
        Tool::Shadow => "Arrastra desde un objeto para darle una sombra en esa dirección y a esa distancia.",
        Tool::Extrude => "Arrastra desde un objeto para extruirlo en profundidad, en esa dirección.",
        Tool::Envelope => "Elige un objeto y arrastra sus ocho tiradores para curvarlo; la paleta tiene envolturas listas.",
        Tool::Perspective => "Elige un objeto y arrastra sus esquinas para ponerlo en perspectiva.",
        Tool::PageTool => "Haz clic en un Lienzo para elegirlo y arrastra sus bordes para cambiar su tamaño. La paleta añade, borra, gira y ordena Lienzos.",
        Tool::Heal => "Pinta sobre manchas y defectos: los cubre con lo que los rodea.",
        Tool::Solarize => "Pinta para solarizar: invierte los tonos claros donde pasa el pincel.",
        Tool::Trace => "Clic en una imagen para vectorizarla. La vista previa cambia con cada opción; arrastra la línea divisoria para comparar. «Vectorizar» deja las curvas en el documento.",
        Tool::Diagram => "Clic en el Lienzo: un diagrama nuevo. Doble clic escribe en un nodo; Tab añade un hijo, ↩ un hermano y ⌫ lo borra. Arrastra un nodo para moverlo o suéltalo sobre otro para colgarlo.",
        Tool::GraphLink => "Arrastra de un nodo a otro para unirlos con una línea (flujos, redes y enlaces entre ramas). Clic en una línea la elige; ⌫ la borra y doble clic escribe su etiqueta.",
        Tool::Chart => "Clic en el Lienzo: un gráfico nuevo; arrastra para darle tamaño. Clic en una columna, un sector o un punto elige su serie. Doble clic abre «Datos del gráfico» para escribir o pegar números.",
        Tool::VEraser => "Elige los objetos y arrastra sobre ellos para borrar las partes por las que pasas (un clic borra un punto; doble clic, el objeto entero). Sin nada elegido no borra.",
        Tool::Contour => "Elige un objeto o un texto artístico y arrastra hacia fuera para una silueta exterior, o hacia su centro para una interior. Sin nada elegido no hace nada.",
        Tool::Blend => "Elige dos objetos (formas o textos artísticos) y arrastra de uno a otro para mezclarlos con pasos intermedios; la mezcla sigue a sus extremos. Sin nada elegido no hace nada.",
        Tool::OnPath => "Elige los objetos y arrástralos hasta un trazado (o haz clic en él): sus copias se reparten a lo largo de él. Arrastra los tiradores del trazado para cambiar el inicio, el final y el espaciado.",
        Tool::Measure => "Arrastra de un punto a otro: la distancia y el ángulo se ven al momento, y dónde cruza los objetos.",
        Tool::Dimension => "Clic en dos puntos y donde va la línea para medir; los puntos se anclan a los objetos y la cota los sigue. Angular: vértice, cada lado y el arco. Segmento: clic en un segmento.",
        Tool::Code => "Clic en el Lienzo: el código elegido, con los datos y el aspecto de las opciones (su vista previa está en ellas). Clic en un código lo elige para cambiarlo.",
        Tool::Formula => "Clic en el Lienzo: una fórmula nueva, escrita ahí mismo. Clic en una fórmula: la editas en el Lienzo (las flechas y Tab la recorren; Esc termina). Clic en una gráfica: sus ajustes.",
        Tool::Deck => "Muestra la vista elegida: arrastra para mover dentro de ella\nla vista o la capa elegida en «Capas»;\npellizca o usa ⌘ con la rueda para acercar.",
        Tool::ShapeBuilder => "Elige formas que se solapen: sus regiones se marcan bajo el puntero. Clic en una región o arrastra por varias para unirlas en una forma; con ⌥, para quitarlas."
    }
}

pub fn is_pixel_brush(t: Tool) -> bool {
    matches!(t, Tool::Brush | Tool::PixelPencil | Tool::Eraser | Tool::Clone | Tool::Blur | Tool::Sharpen | Tool::Smudge | Tool::Dodge | Tool::Burn | Tool::Sponge | Tool::Heal | Tool::Solarize)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BrushSettings {
    pub size: f32,
    pub hardness: f32,
    pub opacity: f32,
    pub flow: f32,
    pub spacing: f32,
    pub strength: f32,
    /// The paper's grain showing through the paint (0: none; chalk, charcoal, pastel…).
    pub grain: f32,
    /// How far each dab strays from the line, a share of the brush's size (spray, dry brush).
    pub scatter: f32,
}

impl Default for BrushSettings {
    fn default() -> Self {
        BrushSettings { size: 48.0, hardness: 0.6, opacity: 1.0, flow: 0.85, spacing: 0.12, strength: 0.5, grain: 0.0, scatter: 0.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShapeOpts {
    pub radius: f64,
    pub sides: u32,
    pub star_points: u32,
    pub inner: f64,
    pub vbrush_width: f64,
    /// The setting of each of the Shape tool's other shapes (by `ShapeKind::idx`).
    pub preset: [f64; ShapeKind::COUNT],
    /// New tables: rows and columns.
    /// A shape of the person's libraries chosen for «Formas y figuras» (library, shape).
    pub user: Option<(u16, u16)>,
    /// New charts: their kind.
    pub chart: crate::chart::ChartKind,
    /// New rectangles: how their corners are cut.
    pub corner: CornerKind,
    /// Which corners the corner type goes to (top left, top right, bottom right, bottom left).
    pub corners: [bool; 4],
    /// New polygons and stars: how round their corners are (0..0.5).
    pub poly_round: f64,
    /// The triangle's and the gear's other settings (by `ShapeKind::idx`; see Geom::Preset).
    pub figure: [[f64; 4]; ShapeKind::COUNT],
}

impl Default for ShapeOpts {
    fn default() -> Self {
        ShapeOpts { radius: 0.0, sides: 6, star_points: 5, inner: 0.5, vbrush_width: 6.0, preset: ShapeKind::ALL.map(|k| k.default_param()), user: None, chart: crate::chart::ChartKind::Column, corner: CornerKind::Rounded, corners: [true; 4], poly_round: 0.0, figure: [[0.0; 4]; ShapeKind::COUNT] }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SelOpts {
    pub op: SelOp,
    pub feather: f32,
    pub tolerance: f32,
    pub contiguous: bool,
}

impl Default for SelOpts {
    fn default() -> Self {
        SelOpts { op: SelOp::New, feather: 0.0, tolerance: 32.0, contiguous: true }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NodePart {
    Anchor,
    In,
    Out,
}

pub enum Drag {
    None,
    /// Deck's viewer: the chosen view moved within it (`start` on the screen, its camera's centre
    /// then), or one of its layers (its move then).
    DeckPan { index: usize, start: Pos2, cx: f64, cy: f64 },
    DeckLayer { index: usize, layer: u64, start: Pos2, dx: f64, dy: f64 },
    /// «Ajuste de texto»: a node of an object's own wrap contour moved on its Lienzo
    /// (src/anchors.rs).
    WrapNode { page: usize, id: u64, index: usize },
    Pan { start_pan: Vec2, start: Pos2 },
    Marquee { page: usize, start: Point, cur: Point, add: bool },
    MoveSel { page: usize, start: Point, orig: Vec<(u64, Node)>, bounds: kurbo::Rect, moved: bool, was_dirty: bool },
    /// A handle of the selection's box: `bounds` in the box's own units, `frame` puts them on
    /// the page (one object's box turns and slants with it).
    Scale { page: usize, handle: usize, frame: Affine, bounds: kurbo::Rect, orig: Vec<(u64, Node)> },
    Rotate { page: usize, center: Point, start_angle: f64, orig: Vec<(u64, Node)> },
    Create { page: usize, tool: Tool, start: Point, node: Option<u64> },
    PenDrag { node: u64 },
    /// The Pen closing the path with a drag on its first node (as it was before, `orig`).
    PenClose { node: u64, orig: PNode },
    Free { page: usize, tool: Tool, pts: Vec<Point> },
    NodeEdit { node: u64, sub: usize, idx: usize, part: NodePart, start: Point, orig: Node },
    Paint { layer: u64 },
    SelShape { page: usize, tool: Tool, start: Point, pts: Vec<Point>, op: SelOp },
    CropDrag { page: usize, start: Point },
    GradientDrag { page: usize, start: Point, cur: Point },
    /// An end or a stop of the chosen object's gradient (the interactive fill).
    GradHandle { page: usize, part: crate::gradedit::GradPart, id: u64, extra: Option<usize> },
    TextSelect { node: u64 },
    ZoomRect { start: Pos2, cur: Pos2 },
    /// A 3-point rectangle or ellipse: the base p0-p1, then the height `h` (phase 2, no button).
    ThreePt { page: usize, tool: Tool, p0: Point, p1: Point, h: f64, phase2: bool },
    /// Transparency, shadow and extrusion: a vector dragged from the object.
    Vector { page: usize, tool: Tool, node: u64, start: Point, cur: Point, orig: Node },
    /// An envelope (kind 0) or perspective (kind 1) handle.
    FxHandle { node: u64, kind: u8, idx: usize, orig: Node },
    /// A bracket of a path text, dragged along its path (`end`: the end bracket).
    PathBracket { node: u64, end: bool },
    /// A handle of a pattern-like fill on the canvas (src/fillgizmo.rs).
    FillGizmo { node: u64, extra: Option<usize>, part: crate::fillgizmo::FillPart, page: usize, start: Point, corner: Point, reach: f64, orig: Paint },
    /// Graph: a diagram's node dragged (onto another, among its siblings, or anywhere in a
    /// network); `moved` once it has gone far enough to be a drag.
    /// A diagram's node dragged: `free`, where it's put (`base`: its offset, a network's node its
    /// centre, when the drag began); otherwise (⌥) among its siblings.
    GraphNode { diagram: u64, node: u32, page: usize, start: Point, cur: Point, moved: bool, base: [f64; 2], free: bool },
    /// Graph: a link being drawn from a node.
    GraphLink { diagram: u64, from: u32, page: usize, cur: Point, side: u8 },
    /// A diagram's node resized by a corner handle, or turned by its rotation handle.
    GraphNodeSize { diagram: u64, node: u32 },
    GraphNodeTurn { diagram: u64, node: u32 },
    /// The knife's line being drawn across objects (Draw and Form).
    KnifeLine { page: usize, start: Point, cur: Point },
    /// The knife drawn freehand, and the eraser's trail (page units).
    KnifeFree { page: usize, pts: Vec<Point> },
    Erase { page: usize, pts: Vec<Point> },
    /// Medir: the line being measured (page units, its ends taken on the objects).
    Measure { page: usize, a: Point, b: Point },
    /// Mezclar: dragged from an object (`from`) towards the one it will blend into.
    BlendDraw { page: usize, from: u64, start: Point, cur: Point },
    /// Objetos en trazado: dragged from the chosen objects towards the path they will go along.
    OnPathDraw { page: usize, start: Point, cur: Point },
    /// Objetos en trazado: a handle of a live group (`which`: 0 where they start, 1 where they
    /// end, 2 the spacing) dragged along its path.
    OnPathHandle { page: usize, group: u64, which: u8 },
    /// A chart's title, subtitle, legend or axis title dragged where it goes (`base`: how far
    /// it was moved when the drag began, chart units).
    ChartPart { chart: u64, part: crate::chart::Part, page: usize, start: Point, base: [f64; 2], moved: bool },
    /// A handle of an advanced repeat on the canvas (src/repeat.rs): `b` is the object's box.
    Repeat { node: u64, part: crate::repeat::RepeatPart, page: usize, b: kurbo::Rect, orig: crate::model::Repeat },
    /// A page edge or corner (0..8, as the selection handles).
    PageResize { page: usize, handle: usize, start: Point, w0: f64, h0: f64 },
    /// A guide being moved with the Move tool (on every page when `all`), parallel to itself:
    /// `cur` is where it is now, `grab` the point it is held by; `moved` once it has changed (its
    /// undo step taken). Dropped on a ruler it goes away (src/guides.rs).
    Guide { page: usize, index: usize, cur: crate::model::Guide, grab: Point, all: bool, moved: bool },
    /// A guide in rotation mode turned by one of its handles about `pivot`: its angle and the
    /// pointer's (degrees) when the handle was pressed.
    GuideTurn { page: usize, index: usize, pivot: Point, cur: crate::model::Guide, from: f64, start: f64, all: bool, moved: bool },
    /// The centre point of a guide in rotation mode slid along it.
    GuidePivot { page: usize, index: usize },
    /// A width point of a variable-width line dragged on the canvas (the Outline tool).
    Width { node: u64, idx: usize },
    /// The handle of a line's whole width (any kind of stroke): where it sits on the line, the
    /// line's normal there, the share of the width the line has there and how its units are
    /// scaled on the page.
    StrokeWidth { node: u64, page: usize, center: Point, normal: kurbo::Vec2, local: f64, scale: f64 },
    /// A calligraphic stroke's nib on the Lienzo: its angle (part 0) or how flat it is (1).
    Nib { node: u64, part: u8, center: eframe::egui::Pos2, major: f32 },
    /// Tabla: choosing cells by dragging over them.
    CellRange { table: u64, page: usize },
    /// Celdas on the empty Lienzo: the area of a new table, dragged.
    TableArea { page: usize, start: Point, cur: Point },
    /// Board: over a chosen table's column (row) tabs, from the one pressed.
    TableTabs { table: u64, page: usize, cols: bool, from: usize },
    /// Board: a line between columns (rows) dragged: the sizes it started from.
    TableLine { table: u64, page: usize, cols: bool, index: usize, start: f64, sizes: Vec<f64> },
    /// Board: a cell's picture or graphic moved inside it (⌥).
    CellObject { table: u64, page: usize, row: usize, col: usize, start: Point, from: (f64, f64) },
    /// Board: a chosen table's «=» (rows) or «||» (columns) handle dragged: rows or columns added
    /// at its end, or empty ones taken away, from the table as it was.
    TableGrow { table: u64, page: usize, cols: bool, start: f64, orig: Box<TableData> },
    /// The selection's centre point being moved.
    Pivot { page: usize },
    /// A box drawn with the Node tool: the nodes inside it are chosen (added to those chosen
    /// with ⇧). `on`: it began on a path being edited (a click there only lets its nodes go).
    NodeMarquee { page: usize, start: Point, cur: Point, add: bool, on: bool },
    /// A stretch between two nodes dragged with the Node tool (src/pennodes.rs): the one from
    /// node `k` of part `sub`, held at `t` along it; `orig` the path as it was, `moved` once it
    /// changed (its undo step taken).
    NodeSeg { node: u64, sub: usize, k: usize, t: f64, start: Point, orig: Node, moved: bool },
    /// The chosen nodes' box (⌥ double click on them, src/pennodes.rs): a handle scales them,
    /// beside a corner they turn about its centre point, which is dragged too. `b` the box as it
    /// was (page units), `orig` the paths as they were.
    NodeBox { page: usize, part: crate::pennodes::BoxPart, b: kurbo::Rect, start: Point, orig: Vec<(u64, Node)>, moved: bool },
    /// One of a live shape's own handles (a rectangle's corner, a star's points).
    ShapeHandle { node: u64, handle: ShapeHandle, start: Point, orig: Node },
    /// Generador de formas: the regions taken so far (in order) along the pointer's way, whether
    /// they're taken away (⌥) and the regions they belong to.
    Build { page: usize, pts: Vec<Point>, picked: Vec<usize>, remove: bool, cache: std::rc::Rc<crate::shapebuilder::Cache> },
    /// The selection being slanted from the middle handle of a side (1 top, 3 right, 5 bottom,
    /// 7 left), the opposite side (or the centre point, with ⌥) staying put.
    Skew { page: usize, handle: usize, frame: Affine, bounds: kurbo::Rect, start: Point, orig: Vec<(u64, Node)> },
}

/// What the pointer is over around the selection's box: a handle scales; just
/// outside a corner the box turns (its rotation handle shows there); just outside the middle
/// handle of a side it slants (its skew handle shows).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HandleZone {
    Scale(usize),
    Rotate(usize),
    Skew(usize),
}

/// Where the rotation and skew handles show beside a corner or a side's middle (screen points
/// out from the box).
pub const ZONE_OUT: f32 = 16.0;

/// The corners of a box `b` (in its own units) once `a` puts it on the screen: top left, top
/// right, bottom right, bottom left in the box's own sense (turned or slanted with its object).
pub fn box_corners(a: Affine, b: kurbo::Rect) -> [Pos2; 4] {
    let q = |x: f64, y: f64| {
        let p = a * Point::new(x, y);
        Pos2::new(p.x as f32, p.y as f32)
    };
    [q(b.x0, b.y0), q(b.x1, b.y0), q(b.x1, b.y1), q(b.x0, b.y1)]
}

/// The handles of a box given by its corners: nw, n, ne, e, se, s, sw, w.
pub fn quad_handles(c: &[Pos2; 4]) -> [Pos2; 8] {
    let mid = |a: Pos2, b: Pos2| Pos2::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
    [c[0], mid(c[0], c[1]), c[1], mid(c[1], c[2]), c[2], mid(c[2], c[3]), c[3], mid(c[3], c[0])]
}

/// The middle of a box given by its corners.
pub fn quad_center(c: &[Pos2; 4]) -> Pos2 {
    Pos2::new((c[0].x + c[1].x + c[2].x + c[3].x) / 4.0, (c[0].y + c[1].y + c[2].y + c[3].y) / 4.0)
}

/// Whether `p` is inside the box given by its corners (turned, slanted or flipped).
pub fn in_quad(c: &[Pos2; 4], p: Pos2) -> bool {
    let mut sign = 0.0f32;
    for i in 0..4 {
        let (a, b) = (c[i], c[(i + 1) % 4]);
        let cross = (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
        if cross.abs() < 1e-4 {
            continue;
        }
        if sign == 0.0 {
            sign = cross.signum();
        } else if cross.signum() != sign {
            return false;
        }
    }
    true
}

/// The zone of the selection box (its corners on screen) under `pos`.
pub fn handle_zone(c: &[Pos2; 4], pos: Pos2) -> Option<HandleZone> {
    let hs = quad_handles(c);
    if let Some(i) = (0..8).find(|i| hs[*i].distance(pos) <= 7.0) {
        return Some(HandleZone::Scale(i));
    }
    if in_quad(c, pos) {
        return None;
    }
    if let Some(i) = [0usize, 2, 4, 6].into_iter().find(|i| (hs[*i].distance(pos) - 7.0) > 0.0 && hs[*i].distance(pos) <= 26.0) {
        return Some(HandleZone::Rotate(i));
    }
    [1usize, 3, 5, 7].into_iter().find(|i| hs[*i].distance(pos) > 7.0 && hs[*i].distance(pos) <= 22.0).map(HandleZone::Skew)
}

/// The resize pointer for a handle pointing `dir` away from the box's middle.
pub fn resize_cursor(dir: Vec2) -> egui::CursorIcon {
    let a = dir.y.atan2(dir.x).to_degrees().rem_euclid(180.0);
    match a {
        a if !(22.5..157.5).contains(&a) => egui::CursorIcon::ResizeHorizontal,
        a if a < 67.5 => egui::CursorIcon::ResizeNwSe,
        a if a < 112.5 => egui::CursorIcon::ResizeVertical,
        _ => egui::CursorIcon::ResizeNeSw,
    }
}

/// The slant that takes the selection box `b` from `start` to `p` by the middle handle `handle`
/// of a side: the opposite side stays (or `fixed`, the centre point, with ⌥); ⇧ keeps it to
/// steps of 15°. Returns it and its angle in degrees.
pub fn skew_affine(b: kurbo::Rect, handle: usize, start: Point, p: Point, fixed: Option<Point>, steps: bool) -> (Affine, f64) {
    let d = p - start;
    let horizontal = matches!(handle, 1 | 5);
    let (moving, opposite) = match handle {
        1 => (b.y0, b.y1),
        5 => (b.y1, b.y0),
        3 => (b.x1, b.x0),
        _ => (b.x0, b.x1),
    };
    let still = fixed.map(|f| if horizontal { f.y } else { f.x }).unwrap_or(opposite);
    let span = moving - still;
    if span.abs() < 1e-6 {
        return (Affine::IDENTITY, 0.0);
    }
    let mut k = if horizontal { d.x } else { d.y } / span;
    if steps {
        let step = 15f64.to_radians();
        k = ((k.atan() / step).round() * step).tan();
    }
    let m = if horizontal { Affine::new([1.0, 0.0, k, 1.0, -k * still, 0.0]) } else { Affine::new([1.0, k, 0.0, 1.0, 0.0, -k * still]) };
    (m, k.atan().to_degrees())
}

/// A handle of a live shape's own settings: a rectangle's corner (its radius),
/// a star's inner point (how sharp its points are and how far they turn), the rounding of a
/// polygon's corners, its outer point (its size).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ShapeHandle {
    Corner(usize),
    Inner,
    Round,
    Outer,
    /// A triangle's apex.
    Apex,
    /// A gear's pitch (0), clearance (1) and root (2) circles.
    Gear(u8),
    /// The shape of an ornamental rectangle corner (how far it reaches or cuts in).
    CornerShape(usize),
}

/// The handles of a live shape (its own units), `min_off` the least they sit from a corner.
pub fn shape_handles(s: &ShapeData, min_off: f64) -> Vec<(ShapeHandle, Point)> {
    match &s.geom {
        Geom::Rect { w, h, .. } => {
            let radii = s.geom.rect_radii().unwrap_or([0.0; 4]);
            let (w, h) = (*w, *h);
            let corners = [(0.0, 0.0, 1.0, 1.0), (w, 0.0, -1.0, 1.0), (w, h, -1.0, -1.0), (0.0, h, 1.0, -1.0)];
            corners
                .iter()
                .enumerate()
                .map(|(i, (cx, cy, dx, dy))| {
                    let off = radii[i].max(min_off);
                    (ShapeHandle::Corner(i), Point::new(cx + dx * off, cy + dy * off))
                })
                .chain({
                    // Ornamental corners: a round handle shapes each one.
                    let kinds = match &s.geom {
                        Geom::Rect { ck: Some(k), .. } => *k,
                        _ => [CornerKind::Rounded; 4],
                    };
                    let frames = crate::model_ext::corner_frames(kurbo::Rect::new(0.0, 0.0, w, h));
                    (0..4).filter_map(move |i| {
                        let (hx, hy) = kinds[i].shape_handle().filter(|_| radii[i] > 0.0)?;
                        let (p, u, v) = frames[i];
                        Some((ShapeHandle::CornerShape(i), p + u * (hx * radii[i]) + v * (hy * radii[i])))
                    })
                })
                .collect()
        }
        Geom::Polygon { star, round, .. } => {
            let pts = s.geom.polygon_points();
            if pts.len() < 2 {
                return vec![];
            }
            let mut v = vec![(ShapeHandle::Outer, pts[0])];
            if *star {
                v.push((ShapeHandle::Inner, pts[1]));
            }
            let t = round.clamp(0.0, 0.5).max(0.14);
            v.push((ShapeHandle::Round, pts[0] + (pts[1] - pts[0]) * t));
            v
        }
        Geom::Preset { kind: ShapeKind::Triangle, w, h, a, x } => {
            let kind = x[0].round().clamp(0.0, 2.0) as u8;
            let [p0, _, p2] = crate::figures::triangle_points(*w, *h, *a / 100.0, kind);
            let e = p0 - p2;
            let along = (x[1].max(min_off)).min(e.hypot() * 0.45) / e.hypot().max(1e-9);
            let mut v = vec![(ShapeHandle::Round, p2 + e * along)];
            if kind == 0 {
                v.push((ShapeHandle::Apex, p0));
            }
            v
        }
        Geom::Preset { kind: ShapeKind::Cog, w, h, x, .. } => {
            let p = crate::figures::gear_params(x);
            let c = Point::new(*w / 2.0, *h / 2.0);
            (0..3).map(|i| (ShapeHandle::Gear(i as u8), Point::new(c.x, c.y - *h / 2.0 * p[i] / 100.0))).collect()
        }
        _ => vec![],
    }
}

/// Whether a shape is edited by its own handles (and its options) rather than by nodes.
pub fn has_shape_handles(g: &Geom) -> bool {
    matches!(g, Geom::Rect { .. } | Geom::Polygon { .. } | Geom::Preset { kind: ShapeKind::Triangle | ShapeKind::Cog, .. })
}

/// What dragging `handle` from `start` to `p` (the shape's own units) does to `geom`;
/// `corners` are the rectangle's corners that change (all of them with none).
pub fn drag_shape_handle(geom: &mut Geom, handle: ShapeHandle, start: Point, p: Point, corners: &[usize], xf: &mut Xf) {
    let radii = geom.rect_radii();
    match (handle, geom) {
        (ShapeHandle::CornerShape(i), Geom::Rect { w, h, ck: Some(kinds), .. }) => {
            // The shape where the pointer is, along the corner's diagonal: for this corner, the
            // chosen ones, or every corner cut the same way.
            let i = i % 4;
            let rad = radii.map(|r| r[i]).unwrap_or(0.0);
            if rad <= 0.0 {
                return;
            }
            let (c, u, v) = crate::model_ext::corner_frames(kurbo::Rect::new(0.0, 0.0, *w, *h))[i];
            let d = p - c;
            let v_new = kinds[i].shape_at((d.dot(u) / rad, d.dot(v) / rad));
            let k0 = kinds[i];
            for j in 0..4 {
                let wanted = if corners.is_empty() || corners.len() >= 4 { kinds[j].same(k0) } else { corners.contains(&j) && kinds[j].same(k0) };
                if j == i || wanted {
                    kinds[j] = kinds[j].with_shape(v_new);
                }
            }
            let _ = start;
        }
        (ShapeHandle::Corner(i), Geom::Rect { w, h, r, rc, .. }) => {
            let dirs = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)];
            let (dx, dy) = dirs[i % 4];
            let most = (w.abs() / 2.0).min(h.abs() / 2.0);
            let now = radii.unwrap_or([0.0; 4]);
            let d = ((p.x - start.x) * dx + (p.y - start.y) * dy) / 2.0;
            let v = (now[i % 4] + d).clamp(0.0, most);
            if corners.is_empty() || corners.len() >= 4 {
                *r = v;
                *rc = None;
            } else {
                let mut each = now;
                for c in corners {
                    each[*c % 4] = v;
                }
                *rc = Some(each);
            }
        }
        (ShapeHandle::Inner, Geom::Polygon { w, h, sides, inner, twist, .. }) => {
            let (rx, ry) = ((*w / 2.0).abs().max(1e-6), (*h / 2.0).abs().max(1e-6));
            let q = ((p.x - *w / 2.0) / rx, (p.y - *h / 2.0) / ry);
            *inner = q.0.hypot(q.1).clamp(0.02, 1.5);
            let count = (*sides).max(3) as f64 * 2.0;
            let step = std::f64::consts::TAU / count;
            let base = -std::f64::consts::FRAC_PI_2 + step;
            let mut d = q.1.atan2(q.0) - base;
            while d > std::f64::consts::PI {
                d -= std::f64::consts::TAU;
            }
            while d < -std::f64::consts::PI {
                d += std::f64::consts::TAU;
            }
            let t = (d / step).clamp(-1.0, 1.0);
            *twist = if t.abs() < 0.04 { 0.0 } else { t };
        }
        (ShapeHandle::Round, g @ Geom::Polygon { .. }) => {
            let pts = g.polygon_points();
            if let (Some(a), Some(b), Geom::Polygon { round, .. }) = (pts.first().copied(), pts.get(1).copied(), g) {
                let e = b - a;
                let t = ((p - a).dot(e) / e.hypot2().max(1e-9)).clamp(0.0, 0.5);
                *round = if t < 0.06 { 0.0 } else { t };
            }
        }
        // A scalene triangle's apex slides along its top.
        (ShapeHandle::Apex, Geom::Preset { w, a, .. }) => {
            *a = (p.x / w.abs().max(1e-9) * 100.0).clamp(0.0, 100.0);
        }
        // A triangle's rounding: how far from its corner along its left side.
        (ShapeHandle::Round, Geom::Preset { kind: ShapeKind::Triangle, w, h, a, x }) => {
            let kind = x[0].round().clamp(0.0, 2.0) as u8;
            let [p0, _, p2] = crate::figures::triangle_points(*w, *h, *a / 100.0, kind);
            let e = p0 - p2;
            let d = ((p - p2).dot(e) / e.hypot().max(1e-9)).max(0.0);
            x[1] = if d < 3.0 { 0.0 } else { d.min(e.hypot() * 0.45) };
        }
        // A gear's circles, by how far from its middle they're dragged (in % of its head).
        (ShapeHandle::Gear(i), Geom::Preset { h, x, .. }) => {
            let r = ((*h / 2.0 - p.y) / (*h / 2.0).max(1e-9) * 100.0).clamp(10.0, 98.0);
            let mut g = crate::figures::gear_params(x);
            g[i.min(2) as usize] = r;
            *x = crate::figures::gear_params(&g);
        }
        (ShapeHandle::Outer, Geom::Polygon { w, h, .. }) => {
            // Bigger or smaller round its middle.
            let c = Point::new(*w / 2.0, *h / 2.0);
            let k = ((p - c).hypot() / (start - c).hypot().max(1e-6)).clamp(0.05, 50.0);
            let (w0, h0) = (*w, *h);
            *w = w0 * k;
            *h = h0 * k;
            xf.set(xf.a() * Affine::translate(((w0 - *w) / 2.0, (h0 - *h) / 2.0)));
        }
        _ => {}
    }
}

/// Whether the tool shows the selection's box with its handles and centre point: Move, and the
/// tools that draw shapes (what they just drew stays selected and can be resized, turned and
/// flipped at once). Fórmula too: the picture to read, or the formula or graph made, stays chosen
/// with its box.
pub fn shows_handles(tool: Tool) -> bool {
    matches!(tool, Tool::Move | Tool::Rect | Tool::Ellipse | Tool::Polygon | Tool::Star | Tool::Shape(_) | Tool::Line | Tool::RectFrame | Tool::EllipseFrame | Tool::Gradient | Tool::Outline | Tool::PageTool | Tool::Eyedropper | Tool::Formula) || is_cut_tool(tool)
}

/// The tools whose selection box has no centre point (a click or a drag from an object's middle
/// is theirs): the Cut group's, and Fórmula (a click on a formula edits it).
pub fn box_without_centre(tool: Tool) -> bool {
    is_cut_tool(tool) || tool == Tool::Formula
}

/// The Cut group's tools (Recortar, Cuchilla, Borrador, Silueta, Mezcla, Objetos en trazado): they
/// work on the chosen objects alone, which stay chosen with their box's handles (size, turn and
/// slant; no centre point, so a drag from an object's middle is the tool's).
pub fn is_cut_tool(tool: Tool) -> bool {
    matches!(tool, Tool::Crop | Tool::Knife | Tool::VEraser | Tool::Contour | Tool::Blend | Tool::OnPath)
}

/// The node under `pt` on a page (top first). Picks the object inside its layer, or the deepest
/// one when `deep`.
pub fn hit_test(page: &Page, pt: Point, tol: f64, deep: bool) -> Option<u64> {
    for layer in page.layers.iter().rev() {
        if !layer.visible || layer.locked {
            continue;
        }
        if layer.is_group() {
            for c in layer.children.iter().rev() {
                if !c.visible || c.locked {
                    continue;
                }
                if node_hit(c, pt, tol) {
                    // A blend's ends, and the objects and the path of objects on a path, are taken
                    // on their own (to move, reshape or colour them).
                    return Some(if deep { deepest(c, pt, tol) } else { crate::blends::end_at(c, pt, tol).or_else(|| crate::onpath::own_at(c, pt, tol)).map(|e| e.id).unwrap_or(c.id) });
                }
            }
        } else if node_hit(layer, pt, tol) {
            return Some(layer.id);
        }
    }
    None
}

/// Every object under `pt` on a page, from the top down, inside groups (as a ⌘-click picks
/// them): successive ⌘-clicks go down this list.
pub fn hits_at(page: &Page, pt: Point, tol: f64) -> Vec<u64> {
    fn walk(n: &Node, pt: Point, tol: f64, out: &mut Vec<u64>) {
        if !n.visible || n.locked {
            return;
        }
        if matches!(n.kind, Kind::Group) && n.blend_spec.is_none() && n.on_path.is_none() && !n.children.is_empty() {
            for c in n.children.iter().rev() {
                walk(c, pt, tol, out);
            }
        } else if node_hit(n, pt, tol) {
            out.push(n.id);
        }
    }
    let mut out = vec![];
    for layer in page.layers.iter().rev() {
        if !layer.visible || layer.locked {
            continue;
        }
        if layer.is_group() {
            for c in layer.children.iter().rev() {
                walk(c, pt, tol, &mut out);
            }
        } else if node_hit(layer, pt, tol) {
            out.push(layer.id);
        }
    }
    out
}

pub(crate) fn deepest(n: &Node, pt: Point, tol: f64) -> u64 {
    // A blend: into its ends; its steps belong to the whole blend.
    if n.blend_spec.is_some() {
        return crate::blends::end_at(n, pt, tol).map(|e| deepest(e, pt, tol)).unwrap_or(n.id);
    }
    // Objects on a path: into its objects and its path; its copies belong to the whole.
    if n.on_path.is_some() {
        return crate::onpath::own_at(n, pt, tol).map(|e| deepest(e, pt, tol)).unwrap_or(n.id);
    }
    // Into groups, and into what a frame or clipping mask holds.
    if n.is_group() || (matches!(n.kind, Kind::Shape(_) | Kind::Text(_)) && !n.children.is_empty()) {
        for c in n.children.iter().rev() {
            if c.visible && !c.locked && node_hit(c, pt, tol) {
                return deepest(c, pt, tol);
            }
        }
    }
    n.id
}

/// Whether `pt` is on the node, or on any copy of its advanced repeat.
pub fn node_hit(n: &Node, pt: Point, tol: f64) -> bool {
    if !n.visible {
        return false;
    }
    if let Some(copies) = n.repeat_instances() {
        return copies.iter().any(|(t, _)| node_hit_once(n, t.inverse() * pt, tol));
    }
    node_hit_once(n, pt, tol)
}

fn node_hit_once(n: &Node, pt: Point, tol: f64) -> bool {
    match &n.kind {
        Kind::Group => n.children.iter().any(|c| node_hit(c, pt, tol)),
        Kind::Shape(s) => {
            let inv = s.xf.a().inverse();
            let lp = inv * pt;
            let scale = s.xf.a().determinant().abs().sqrt().max(1e-6);
            let ltol = tol / scale;
            // A chart, a diagram or a package is taken anywhere in its box (a click inside its
            // frame), as a picture is.
            if matches!(s.geom, Geom::Chart(_) | Geom::Diagram(_) | Geom::Pack(_) | Geom::Table(_) | Geom::Code(_) | Geom::Math(_) | Geom::Dim(_)) {
                return s.local_bounds().inflate(ltol, ltol).contains(lp);
            }
            let bez = s.geom.to_bez();
            let sw = if s.stroke.lines.is_empty() { s.stroke.width } else { 2.0 * s.stroke.band_width() };
            let bb = s.local_bounds().inflate(ltol + sw, ltol + sw);
            if !bb.contains(lp) {
                return false;
            }
            if (!s.fill.is_none() || s.frame || !n.children.is_empty()) && bez.contains(lp) {
                return true;
            }
            let reach = ltol + if s.stroke.visible() { sw / 2.0 } else { 0.0 };
            let near = bez.segments().any(|seg| seg.nearest(lp, 0.1).distance_sq <= reach * reach);
            near
        }
        Kind::Text(t) => {
            let lp = t.xf.a().inverse() * pt;
            crate::selbox::text_hit_box(n, t).inflate(tol, tol).contains(lp)
        }
        Kind::Pixel(p) => {
            let lp = p.xf.a().inverse() * pt;
            if !p.local_bounds().contains(lp) {
                return false;
            }
            // A picture with layers is taken anywhere on its canvas.
            if !n.children.is_empty() {
                return true;
            }
            let (x, y) = (lp.x.max(0.0) as u32, lp.y.max(0.0) as u32);
            p.raster.0.pixel(x.min(p.raster.w() - 1), y.min(p.raster.h() - 1)).map(|c| c.alpha() > 8).unwrap_or(false)
        }
        Kind::Adjust(_) => false,
    }
}

/// Handles of a selection box in screen space: nw, n, ne, e, se, s, sw, w.
pub fn handle_points(r: Rect) -> [Pos2; 8] {
    let (l, t, rr, b, cx, cy) = (r.left(), r.top(), r.right(), r.bottom(), r.center().x, r.center().y);
    [Pos2::new(l, t), Pos2::new(cx, t), Pos2::new(rr, t), Pos2::new(rr, cy), Pos2::new(rr, b), Pos2::new(cx, b), Pos2::new(l, b), Pos2::new(l, cy)]
}

/// Resizes a node by `m` (page space). When the change keeps the object's own axes (it scales
/// along them, turned or not: its own box scaled), frames, rectangles and ellipses change size
/// (strokes and text keep theirs) and paths move their nodes; otherwise, and for pixels and
/// artistic text, it scales. A picture inside a frame stays (the frame crops it), as in page
/// layout apps.
pub fn resize_node(n: &mut Node, m: Affine, top: bool) {
    // The change in the object's own units, when it keeps them axis-aligned.
    let own = |xf: Affine| {
        let a = xf.inverse() * m * xf;
        let c = a.as_coeffs();
        (c[1].abs() < 1e-7 && c[2].abs() < 1e-7).then_some(a)
    };
    match &mut n.kind {
        // A text frame grows or shrinks and its text flows again (as in layout apps); artistic
        // text is an object of its own size: it scales, its letters with it.
        Kind::Text(t) if t.kind == TextKind::Frame && own(t.xf.a()).is_some() => {
            let xf = t.xf.a();
            let a = own(xf).unwrap_or(Affine::IDENTITY);
            let r = a.transform_rect_bbox(kurbo::Rect::new(0.0, 0.0, t.w, t.h));
            t.xf.set(xf * Affine::translate((r.x0, r.y0)));
            t.w = r.width().max(4.0);
            t.h = r.height().max(4.0);
        }
        // A diagram scales as a whole (its layout keeps its own sizes), as a picture does; so
        // does a package (its measurements are set in Pack).
        Kind::Shape(s) if matches!(s.geom, Geom::Diagram(_) | Geom::Pack(_) | Geom::Code(_) | Geom::Math(_) | Geom::Dim(_)) => s.xf.set(m * s.xf.a()),
        // A chart's box is what it shows: the frame it's laid out in grows or shrinks as much.
        Kind::Shape(s) if matches!(s.geom, Geom::Chart(_)) && own(s.xf.a()).is_some() => {
            let xf = s.xf.a();
            let a = own(xf).unwrap_or(Affine::IDENTITY);
            let lb = s.local_bounds();
            let r = a.transform_rect_bbox(lb);
            s.xf.set(xf * Affine::translate((r.x0 - lb.x0, r.y0 - lb.y0)));
            if let Geom::Chart(c) = &mut s.geom {
                let (sw, sh) = ((c.w - lb.width()).max(0.0), (c.h - lb.height()).max(0.0));
                c.w = (r.width() + sw).max(20.0);
                c.h = (r.height() + sh).max(20.0);
            }
        }
        Kind::Shape(s) if !matches!(s.geom, Geom::Path(_)) && own(s.xf.a()).is_some() => {
            let xf = s.xf.a();
            let a = own(xf).unwrap_or(Affine::IDENTITY);
            let ac = a.as_coeffs();
            let (sx, sy) = (ac[0], ac[3]);
            let lb = s.local_bounds();
            let r = a.transform_rect_bbox(lb);
            s.xf.set(xf * Affine::translate((r.x0 - lb.x0, r.y0 - lb.y0)));
            let (w, h) = (r.width().max(0.5), r.height().max(0.5));
            if let Some((gw, gh)) = s.geom.size_mut() {
                *gw = w;
                *gh = h;
            }
            if sx < 0.0 || sy < 0.0 {
                let flip = Affine::translate((w / 2.0, h / 2.0)) * Affine::scale_non_uniform(sx.signum(), sy.signum()) * Affine::translate((-w / 2.0, -h / 2.0));
                s.xf.set(s.xf.a() * flip);
            }
        }
        Kind::Shape(s) if own(s.xf.a()).is_some() => {
            let xf = s.xf.a();
            let a = xf.inverse() * m * xf;
            if let Geom::Path(p) = &mut s.geom {
                for sp in &mut p.subs {
                    for nd in &mut sp.nodes {
                        for q in [&mut nd.p, &mut nd.cin, &mut nd.cout] {
                            let v = a * Point::new(q[0], q[1]);
                            *q = [v.x, v.y];
                        }
                    }
                }
            }
        }
        Kind::Shape(s) => s.xf.set(m * s.xf.a()),
        Kind::Text(t) => t.xf.set(m * t.xf.a()),
        Kind::Pixel(p) => p.xf.set(m * p.xf.a()),
        _ => {}
    }
    if let Some(mk) = &mut n.mask {
        mk.xf.set(m * mk.xf.a());
    }
    // Objects on a path: where its objects were laid moves with them.
    if let Some(s) = n.on_path.as_deref_mut() {
        s.moved_by(m);
    }
    // A contour (Silueta) keeps its proportion to the object: its steps grow or shrink with it
    // (asked for on 2026-12-29), by how much its area changes.
    if let Some(c) = n.vfx.contour.as_mut() {
        let k = m.determinant().abs().sqrt();
        if k.is_finite() && k > 1e-6 {
            c.offset *= k;
        }
    }
    let is_frame = matches!(&n.kind, Kind::Shape(s) if s.frame);
    if matches!(n.kind, Kind::Pixel(_)) {
        // A picture's layers follow its pixels exactly (one object: its texts and lines scale
        // with it).
        for c in &mut n.children {
            c.transform_by(m);
        }
    } else if n.is_group() || (!is_frame && !top) || (!is_frame && !n.children.is_empty()) {
        for c in &mut n.children {
            resize_node(c, m, false);
        }
    }
}

/// Scaled as a whole by `k` (⇧ while scaling): besides its geometry, everything that has a size
/// — strokes and their several lines, extra fills' strokes, corner radii, shadows, glows,
/// blurs, bevels, extrusion depth, a stroke pattern's width — and, all the way down, what it
/// holds: a group's members and the content of a frame or clipping mask (moved by `m`).
pub fn scale_whole(n: &mut Node, m: Affine, k: f64) {
    let k = if k.is_finite() && k > 0.0 { k } else { return };
    let st = |s: &mut StrokeStyle| {
        s.width *= k;
        s.line_gap *= k;
        for l in &mut s.lines {
            l.width *= k;
            l.gap *= k;
        }
    };
    match &mut n.kind {
        Kind::Shape(s) => {
            st(&mut s.stroke);
            if let Geom::Rect { r, rc, .. } = &mut s.geom {
                *r *= k;
                if let Some(c) = rc {
                    for v in c.iter_mut() {
                        *v *= k;
                    }
                }
            }
        }
        Kind::Text(t) => st(&mut t.stroke),
        _ => {}
    }
    for a in &mut n.appearance {
        if let Appearance::Stroke(s) = a {
            st(s);
        }
    }
    let e = &mut n.effects;
    for sh in [&mut e.drop_shadow, &mut e.inner_shadow, &mut e.outer_glow, &mut e.inner_glow] {
        sh.blur *= k;
        sh.dx *= k;
        sh.dy *= k;
    }
    e.gaussian_blur *= k;
    e.bevel.size *= k;
    if let Some((_, w)) = &mut e.outline {
        *w *= k;
    }
    if let Some((d, _)) = &mut e.motion_blur {
        *d *= k;
    }
    if let Some(x) = &mut n.vfx.extrude {
        x.depth *= k;
    }
    // A picture's layers were scaled with it, whole, by resize_node.
    if matches!(n.kind, Kind::Pixel(_)) {
        return;
    }
    // A frame's content and a mask's: moved and scaled with it (a group's members were moved by
    // resize_node already).
    let is_frame = matches!(&n.kind, Kind::Shape(_)) && !n.children.is_empty();
    for c in &mut n.children {
        if is_frame && !matches!(&n.kind, Kind::Group) {
            let framed = matches!(&n.kind, Kind::Shape(s) if s.frame);
            if framed {
                resize_node(c, m, false);
            }
        }
        scale_whole(c, m, k);
    }
}

/// An artistic text scaled on the Lienzo: its scale becomes its letters' size (and, when it was
/// stretched, their horizontal scale), so Tamaño shows the size it has now; where it is, its turn
/// and its slant stay. What has a size in points goes with it (baseline shift, the letters' own
/// stroke and lines, indents and spacing, a character moved on its own). Text on a path keeps its
/// scale. Returns whether it changed.
pub fn bake_artistic_scale(doc: &mut Document, id: u64) -> bool {
    let Some(n) = doc.get(id) else { return false };
    let Kind::Text(t) = &n.kind else { return false };
    if t.kind != TextKind::Artistic || t.opts.path.is_some() {
        return false;
    }
    let c = t.xf.a().as_coeffs();
    let (sx, sy) = (c[0].hypot(c[1]), c[2].hypot(c[3]));
    if !(sx > 1e-6 && sy > 1e-6 && sx.is_finite() && sy.is_finite()) || ((sx - 1.0).abs() < 1e-4 && (sy - 1.0).abs() < 1e-4) {
        return false;
    }
    let sid = t.story;
    // An artistic text has its story to itself.
    if !doc.story(sid).is_some_and(|s| s.frames.len() <= 1) {
        return false;
    }
    let (k, r) = (sy, sx / sy);
    let stretch = Affine::scale_non_uniform(sx, sy);
    let undo = stretch.inverse();
    let line = |s: &mut StrokeStyle| {
        s.width *= k;
        s.line_gap *= k;
        for l in &mut s.lines {
            l.width *= k;
            l.gap *= k;
        }
    };
    let fix = |f: &mut CharFmt| {
        f.size = (f.size * k).max(0.1);
        f.baseline *= k;
        f.hscale = (f.hscale * r).clamp(1.0, 10_000.0);
        f.under.weight *= k;
        f.under.offset *= k;
        f.strike_opts.weight *= k;
        f.strike_opts.offset *= k;
        if let Some(st) = f.stroke.as_mut() {
            line(&mut st.style);
        }
        // A character moved, scaled or turned on its own: the same, in the new units.
        if let Some(p) = f.place.as_mut() {
            *p = (stretch * Affine::new(*p) * undo).as_coeffs();
        }
    };
    if let Some(s) = doc.story_mut(sid) {
        for p in &mut s.paras {
            for run in &mut p.runs {
                fix(&mut run.fmt);
            }
            let pf = &mut p.fmt;
            for v in [&mut pf.first_indent, &mut pf.left_indent, &mut pf.right_indent, &mut pf.last_indent, &mut pf.tab_every] {
                *v *= sx;
            }
            pf.space_before *= sy;
            pf.space_after *= sy;
            if let Leading::Fixed(v) = &mut pf.leading {
                *v *= sy;
            }
            for tb in &mut pf.tabs {
                tb.pos *= sx;
            }
        }
    }
    if let Some(n) = doc.get_mut(id) {
        if let Kind::Text(t) = &mut n.kind {
            t.xf.set(t.xf.a() * undo);
            // Until the layout measures it again.
            t.w *= sx;
            t.h *= sy;
            line(&mut t.stroke);
        }
        for a in &mut n.appearance {
            if let Appearance::Stroke(s) = a {
                line(s);
            }
        }
    }
    true
}

/// Self-checks of `bake_artistic_scale`: an artistic text of 48 pt scaled twice its size becomes
/// 96 pt with no scale left and its corner where it was; stretched 3 × 1.5, 72 pt at 200 %.
pub fn bake_checks() -> Vec<(String, bool)> {
    let nd = crate::sample::NewDoc { title: "Escala".into(), kind: DocKind::Vector, w: 600.0, h: 600.0, pages: 1, facing: false, margins: 36.0, columns: 1, gutter: 12.0, bleed: 0.0, dpi: 300.0, unit: Unit::Mm, color: ColorMode::Rgb, profile: None, transparent: false };
    let mut out = vec![];
    for (sx, sy, size, hs) in [(2.0, 2.0, 96.0, 100.0), (3.0, 1.5, 72.0, 200.0)] {
        let mut doc = crate::sample::new_document(&nd);
        let cf = CharFmt { size: 48.0, baseline: 2.0, ..Default::default() };
        let (mut n, sid) = crate::sample::text_node(&mut doc, "Texto artístico", 0.0, 0.0, 300.0, 60.0, vec![Para::new("Escala", "[Párrafo básico]", cf, ParaFmt::default())], 1);
        let id = n.id;
        if let Kind::Text(t) = &mut n.kind {
            t.kind = TextKind::Artistic;
            t.xf.set(Affine::translate((100.0, 80.0)) * Affine::rotate(0.3) * Affine::scale_non_uniform(sx, sy));
        }
        if let Some(l) = doc.pages.first_mut().and_then(|p| p.layers.first_mut()) {
            l.children.push(n);
        }
        let changed = bake_artistic_scale(&mut doc, id);
        let f = doc.story(sid).and_then(|s| s.paras.first()).and_then(|p| p.runs.first()).map(|r| r.fmt.clone()).unwrap_or_default();
        let c = match doc.get(id).map(|n| &n.kind) {
            Some(Kind::Text(t)) => t.xf.a().as_coeffs(),
            _ => [0.0; 6],
        };
        let unit = (c[0].hypot(c[1]) - 1.0).abs() < 1e-6 && (c[2].hypot(c[3]) - 1.0).abs() < 1e-6;
        let kept = (c[4] - 100.0).abs() < 1e-6 && (c[5] - 80.0).abs() < 1e-6;
        let ok = changed && (f.size - size).abs() < 1e-6 && (f.hscale - hs).abs() < 1e-6 && (f.baseline - 2.0 * sy).abs() < 1e-6 && unit && kept;
        out.push((format!("texto artístico escalado {sx}×{sy}: Tamaño {:.1} pt (esperado {size}), escala H {:.0} %, sin escala en su transformación ({unit}), en su sitio ({kept})", f.size, f.hscale), ok));
    }
    out
}

/// The change that takes a selection whose box (its outline's outer edge included) is `b` and
/// whose geometry alone spans `gb` to the box `to` (x1 < x0 or y1 < y0 flip it): the outline
/// keeps its width, so the geometry fills `to` less the outline and the new box is exactly `to`.
pub fn outline_resize(gb: kurbo::Rect, b: kurbo::Rect, to: kurbo::Rect) -> Affine {
    let (il, it, ir, ib) = ((gb.x0 - b.x0).max(0.0), (gb.y0 - b.y0).max(0.0), (b.x1 - gb.x1).max(0.0), (b.y1 - gb.y1).max(0.0));
    let (dx, dy) = (if to.x1 >= to.x0 { 1.0 } else { -1.0 }, if to.y1 >= to.y0 { 1.0 } else { -1.0 });
    let fit = |span: f64, a: f64, z: f64, g: f64, dir: f64| if g < 1e-6 { 1.0 } else { dir * ((span.abs() - a - z) / g).max(1e-3) };
    let sx = fit(to.x1 - to.x0, il, ir, gb.width(), dx);
    let sy = fit(to.y1 - to.y0, it, ib, gb.height(), dy);
    // A line with no width (or height) keeps it and moves with the box's middle.
    let ox = if gb.width() < 1e-6 { gb.x0 + (to.x0 + to.x1 - b.x0 - b.x1) / 2.0 } else { to.x0 + dx * il };
    let oy = if gb.height() < 1e-6 { gb.y0 + (to.y0 + to.y1 - b.y0 - b.y1) / 2.0 } else { to.y0 + dy * it };
    Affine::translate((ox, oy)) * Affine::scale_non_uniform(sx, sy) * Affine::translate((-gb.x0, -gb.y0))
}

pub fn replace_node(doc: &mut Document, id: u64, n: Node) {
    if let Some(slot) = doc.get_mut(id) {
        *slot = n;
    }
}

/// Snapping: moves `delta` so the moving box's edges or centre land on page edges, margins,
/// guides or other objects within `tol`. Returns the snapped delta and the lines hit.
/// What snaps on page `page`: the lines across (x) and down (y) of its edges and centre, margins,
/// columns and their gutters, the bleed, its guides and its master's, and the edges and centres
/// of the objects not in `skip`.
pub fn snap_lines(tab: &DocTab, page: usize, skip: &[u64]) -> (Vec<f64>, Vec<f64>) {
    let Some(p) = tab.pages().get(page) else { return (vec![], vec![]) };
    let [t, l, b, r] = p.margins;
    let (l, r) = if !tab.masters_view && tab.doc.is_left_page(page) { (r, l) } else { (l, r) };
    let mut xs = vec![0.0, p.w / 2.0, p.w, l, p.w - r];
    let mut ys = vec![0.0, p.h / 2.0, p.h, t, p.h - b];
    if p.columns > 1 {
        let n = p.columns as f64;
        let cw = (p.w - l - r - p.gutter * (n - 1.0)) / n;
        for c in 1..p.columns {
            let x0 = l + c as f64 * (cw + p.gutter) - p.gutter;
            xs.extend([x0, x0 + p.gutter]);
        }
    }
    let bleed = tab.doc.bleed;
    if bleed > 0.0 {
        xs.extend([-bleed, p.w + bleed]);
        ys.extend([-bleed, p.h + bleed]);
    }
    let master = if tab.masters_view { None } else { p.master.and_then(|m| tab.doc.masters.get(m)) };
    // Inclined guides aren't lines across or down (snapping.rs snaps onto them).
    for g in p.guides.iter().chain(master.map(|m| m.guides.iter()).into_iter().flatten()).filter(|g| !g.inclined()) {
        if g.vertical {
            xs.push(g.pos);
        } else {
            ys.push(g.pos);
        }
    }
    for layer in &p.layers {
        let items: Vec<&Node> = if layer.is_group() { layer.children.iter().collect() } else { vec![layer] };
        for c in items {
            if skip.contains(&c.id) || !c.visible {
                continue;
            }
            if let Some(b) = c.page_bounds() {
                xs.extend([b.x0, b.center().x, b.x1]);
                ys.extend([b.y0, b.center().y, b.y1]);
            }
        }
    }
    (xs, ys)
}

/// A point (the rulers' zero, a guide) snapped to what snaps on the page within `tol`, each axis
/// on its own. Returns the point and the lines it landed on.
pub fn snap_point(tab: &DocTab, page: usize, p: Point, tol: f64, skip: &[u64]) -> (Point, Vec<(bool, f64)>) {
    let (xs, ys) = snap_lines(tab, page, skip);
    let near = |cands: &[f64], v: f64| cands.iter().copied().filter(|c| (c - v).abs() <= tol).min_by(|a, b| (a - v).abs().total_cmp(&(b - v).abs()));
    let mut out = p;
    let mut lines = vec![];
    if let Some(x) = near(&xs, p.x) {
        out.x = x;
        lines.push((true, x));
    }
    if let Some(y) = near(&ys, p.y) {
        out.y = y;
        lines.push((false, y));
    }
    (out, lines)
}

// Snapping lives in snapping.rs (every kind of target, chosen in the magnet's list).
pub use crate::snapping::{snap_targets, SnapOpts};

pub fn constrain(start: Point, p: Point, square: bool, center: bool) -> kurbo::Rect {
    let mut d = p - start;
    if square {
        let s = d.x.abs().max(d.y.abs());
        d = kurbo::Vec2::new(s * if d.x < 0.0 { -1.0 } else { 1.0 }, s * if d.y < 0.0 { -1.0 } else { 1.0 });
    }
    if center {
        kurbo::Rect::new(start.x - d.x.abs(), start.y - d.y.abs(), start.x + d.x.abs(), start.y + d.y.abs())
    } else {
        kurbo::Rect::from_points(start, start + d)
    }
}

/// Splits a shape's outline at the point nearest to `pt` (page space). A closed path opens
/// there; an open path is cut in two and the second half is returned.
pub fn cut_path(n: &mut Node, pt: Point, tol: f64) -> Option<VPath> {
    let Kind::Shape(s) = &mut n.kind else { return None };
    if !matches!(s.geom, Geom::Path(_)) {
        s.geom = Geom::Path(VPath::from_bez(&s.geom.to_bez()));
    }
    let lp = s.xf.a().inverse() * pt;
    let Geom::Path(path) = &mut s.geom else { return None };
    let mut best: Option<(usize, usize, f64, f64)> = None;
    for (si, sp) in path.subs.iter().enumerate() {
        let n = sp.nodes.len();
        let segs = if sp.closed { n } else { n.saturating_sub(1) };
        for i in 0..segs {
            let a = sp.nodes[i];
            let b = sp.nodes[(i + 1) % n];
            let c = kurbo::CubicBez::new((a.p[0], a.p[1]), (a.cout[0], a.cout[1]), (b.cin[0], b.cin[1]), (b.p[0], b.p[1]));
            let nr = c.nearest(lp, 0.01);
            if best.map(|x| nr.distance_sq < x.3).unwrap_or(true) {
                best = Some((si, i, nr.t, nr.distance_sq));
            }
        }
    }
    let (si, i, t, d2) = best?;
    if d2 > tol * tol * 4.0 {
        return None;
    }
    let sp = &mut path.subs[si];
    let n_nodes = sp.nodes.len();
    let a = sp.nodes[i];
    let b = sp.nodes[(i + 1) % n_nodes];
    let c = kurbo::CubicBez::new((a.p[0], a.p[1]), (a.cout[0], a.cout[1]), (b.cin[0], b.cin[1]), (b.p[0], b.p[1]));
    let (l, r) = (c.subsegment(0.0..t), c.subsegment(t..1.0));
    let mid = PNode { p: [l.p3.x, l.p3.y], cin: [l.p2.x, l.p2.y], cout: [r.p1.x, r.p1.y], smooth: true, sym: false, connector: false };
    sp.nodes[i].cout = [l.p1.x, l.p1.y];
    sp.nodes[(i + 1) % n_nodes].cin = [r.p2.x, r.p2.y];
    if sp.closed {
        let mut nodes = vec![PNode { cin: mid.p, ..mid }];
        for k in 1..=n_nodes {
            nodes.push(sp.nodes[(i + k) % n_nodes]);
        }
        nodes.push(PNode { cout: mid.p, ..mid });
        sp.nodes = nodes;
        sp.closed = false;
        None
    } else {
        let tail: Vec<PNode> = std::iter::once(PNode { cin: mid.p, ..mid }).chain(sp.nodes[i + 1..].iter().copied()).collect();
        sp.nodes.truncate(i + 1);
        sp.nodes.push(PNode { cout: mid.p, ..mid });
        Some(VPath { subs: vec![SubPath { nodes: tail, closed: false }] })
    }
}

/// Smooths freehand points into a curve: thins the points, passes a Catmull-Rom spline through
/// them (smooth everywhere), then fits as few Bézier segments as the accuracy allows.
pub fn fit_freehand(pts: &[Point], accuracy: f64) -> VPath {
    let mut thin: Vec<Point> = vec![];
    for p in pts {
        if thin.last().map(|l| (*l - *p).hypot() >= accuracy * 2.0).unwrap_or(true) {
            thin.push(*p);
        }
    }
    if let (Some(l), Some(p)) = (thin.last().copied(), pts.last().copied()) {
        if l != p {
            thin.push(p);
        }
    }
    let mut b = BezPath::new();
    if thin.len() < 2 {
        if let Some(f) = pts.first() {
            b.move_to(*f);
            b.line_to(*pts.last().unwrap());
        }
        return VPath::from_bez(&b);
    }
    b.move_to(thin[0]);
    for i in 0..thin.len() - 1 {
        let p0 = if i == 0 { thin[0] } else { thin[i - 1] };
        let (p1, p2) = (thin[i], thin[i + 1]);
        let p3 = if i + 2 < thin.len() { thin[i + 2] } else { p2 };
        let c1 = p1 + (p2 - p0) / 6.0;
        let c2 = p2 - (p3 - p1) / 6.0;
        b.curve_to(c1, c2, p2);
    }
    let opts = kurbo::simplify::SimplifyOptions::default().angle_thresh(0.6);
    let s = kurbo::simplify::simplify_bezpath(b.elements().iter().cloned(), accuracy, &opts);
    VPath::from_bez(if s.elements().len() > 1 { &s } else { &b })
}

/// Gives copies of text frames their own copies of the stories they show.
pub fn duplicate_stories(doc: &mut Document, ids: &[u64]) {
    for id in ids {
        let mut frames = vec![];
        if let Some(n) = doc.get(*id) {
            n.walk(&mut |c| {
                if let Kind::Text(t) = &c.kind {
                    frames.push((c.id, t.story));
                }
            });
        }
        for (fid, sid) in frames {
            if let Some(s) = doc.story(sid).cloned() {
                let nsid = doc.new_id();
                doc.stories.push(Story { id: nsid, paras: s.paras, frames: vec![fid], notes: s.notes });
                if let Some(Node { kind: Kind::Text(t), .. }) = doc.get_mut(fid) {
                    t.story = nsid;
                }
            }
        }
    }
}

/// A new object for a drawing tool covering `r`.
pub fn new_shape_node(id: u64, tool: Tool, r: kurbo::Rect, fill: &Paint, stroke: &StrokeStyle, o: &ShapeOpts, doc: &mut Document) -> Node {
    let (w, h) = (r.width().max(1.0), r.height().max(1.0));
    let mk = |geom: Geom, name: &str, fill: Paint, stroke: StrokeStyle, frame: bool| Node::new(id, name, Kind::Shape(ShapeData { geom, fill, stroke, xf: Xf::translate(r.x0, r.y0), frame }));
    match tool {
        Tool::Rect => {
            let kinds: [CornerKind; 4] = std::array::from_fn(|i| if o.corners[i] { o.corner } else { CornerKind::Rounded });
            mk(Geom::Rect { w, h, r: o.radius, rc: None, ck: kinds.iter().any(|k| *k != CornerKind::Rounded).then_some(kinds) }, "Rectángulo", fill.clone(), stroke.clone(), false)
        }
        Tool::Ellipse => mk(Geom::Ellipse { w, h }, "Elipse", fill.clone(), stroke.clone(), false),
        Tool::Polygon => mk(Geom::Polygon { w, h, sides: o.sides, star: false, inner: o.inner, round: o.poly_round, twist: 0.0 }, "Polígono", fill.clone(), stroke.clone(), false),
        Tool::Star => mk(Geom::Polygon { w, h, sides: o.star_points, star: true, inner: o.inner, round: o.poly_round, twist: 0.0 }, "Estrella", fill.clone(), stroke.clone(), false),
        Tool::Shape(k) => {
            let x = o.figure[k.idx()];
            // An isosceles or equilateral triangle keeps its apex in the middle; an equilateral
            // one its height to its base.
            let (a, h) = match (k, x[0].round() as i64) {
                (ShapeKind::Triangle, 2) => (50.0, crate::figures::equilateral_height(w)),
                (ShapeKind::Triangle, 1) => (50.0, h),
                _ => (o.preset[k.idx()], h),
            };
            let geom = Geom::Preset { kind: k, w, h, a, x };
            if k.closed() {
                mk(geom, k.name(), fill.clone(), stroke.clone(), false)
            } else {
                // Open shapes (the spiral) take the stroke, or a thin black line.
                let st = if stroke.visible() { stroke.clone() } else { StrokeStyle::solid(Rgba::BLACK, 1.0) };
                mk(geom, k.name(), Paint::None, st, false)
            }
        }
        Tool::Line => {
            let st = if stroke.visible() { stroke.clone() } else { StrokeStyle::solid(Rgba::BLACK, 1.0) };
            Node::new(id, "Línea", Kind::Shape(ShapeData { geom: Geom::Path(VPath { subs: vec![SubPath { nodes: vec![PNode::corner(r.x0, r.y0), PNode::corner(r.x1, r.y1)], closed: false }] }), fill: Paint::None, stroke: st, xf: Xf::default(), frame: false }))
        }
        Tool::RectFrame => mk(Geom::Rect { w, h, r: 0.0, rc: None, ck: None }, "Marco de imagen", Paint::None, StrokeStyle::default(), true),
        Tool::EllipseFrame => mk(Geom::Ellipse { w, h }, "Marco elíptico", Paint::None, StrokeStyle::default(), true),
        Tool::Chart => {
            let mut c = crate::chart::Chart::new(o.chart);
            c.w = w;
            c.h = h;
            mk(Geom::Chart(Box::new(c)), o.chart.name(), Paint::None, StrokeStyle::default(), false)
        }
        Tool::FrameText => {
            let sid = doc.new_id();
            let style = doc.para_style("Cuerpo").or_else(|| doc.para_styles.first()).cloned().unwrap();
            doc.stories.push(Story::new(sid, vec![Para::new("", &style.name, style.char.clone(), style.para.clone())], vec![id]));
            Node::new(id, "Marco de texto", Kind::Text(TextData { kind: TextKind::Frame, w, h, xf: Xf::translate(r.x0, r.y0), story: sid, columns: 1, gutter: 12.0, inset: 0.0, valign: VAlign::Top, fill: Paint::None, stroke: StrokeStyle::default(), opts: FrameOpts::default() }))
        }
        _ => mk(Geom::Rect { w, h, r: 0.0, rc: None, ck: None }, "Rectángulo", fill.clone(), stroke.clone(), false),
    }
}

/// Follows the pointer while a new object is being dragged out.
pub fn update_created(n: &mut Node, tool: Tool, end: Point, r: kurbo::Rect) {
    let (w, h) = (r.width().max(0.5), r.height().max(0.5));
    match &mut n.kind {
        Kind::Shape(s) => {
            if tool == Tool::Line {
                if let Geom::Path(p) = &mut s.geom {
                    p.subs[0].nodes[1] = PNode::corner(end.x, end.y);
                }
                return;
            }
            s.xf = Xf::translate(r.x0, r.y0);
            if let Some((gw, gh)) = s.geom.size_mut() {
                *gw = w;
                *gh = h;
            }
        }
        Kind::Text(t) => {
            t.xf = Xf::translate(r.x0, r.y0);
            t.w = w;
            t.h = h;
        }
        _ => {}
    }
}

pub fn sel_op(m: eframe::egui::Modifiers, default: SelOp) -> SelOp {
    match (m.shift, m.alt) {
        (true, true) => SelOp::Intersect,
        (true, false) => SelOp::Add,
        (false, true) => SelOp::Subtract,
        _ => default,
    }
}
