//! Logical coordinates shared by painting, pointer hit testing and keyboard navigation.
use airwindows_editor::Rect;
use rs_consolidated::EditorSize;
use rs_consolidated_catalog::{Collection, Direction};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Menu {
    Collection,
    Category,
    Options,
    Choices(usize),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Target {
    None,
    Browse,
    Search,
    Clear,
    AllResults,
    Menu(Menu),
    Row(usize),
    Order,
    Favorite,
    Jog(Direction),
    Knob(usize),
    Text(usize),
    Bypass,
    Read,
    Notes,
    Mono,
    MonoOnly,
    Reset,
    Startup,
    Collection(Collection),
    Category(Option<&'static str>),
    Choice(usize, usize),
    Play,
    Input,
    Stop,
}
pub(super) const LEFT: f32 = 300.;
pub(super) const TOP: f32 = 64.;
pub(super) const BAR: f32 = 50.;
pub(super) const ROW: f32 = 31.;
pub(super) const FIRST: f32 = TOP + 140.;
pub(super) const FOOT: f32 = 34.;

pub(super) struct Geometry {
    pub root: Rect,
    pub browse: bool,
    pub body: Rect,
    pub bottom: f32,
    pub app: bool,
}

impl Geometry {
    pub(super) fn new(size: EditorSize, browse: bool, app: bool) -> Self {
        let w = size.width.max(1) as f32;
        let h = size.height.max(1) as f32;
        let scale = (w / 1200.).min(h / 750.);
        let root = Rect::new(0., 0., w / scale, h / scale);
        let x = if browse { LEFT } else { 0. };
        let bottom = root.h - FOOT - if app { 44. } else { 0. };
        let body = Rect::new(x, TOP + BAR, root.w - x, bottom - TOP - BAR);
        Self {
            root,
            browse,
            body,
            bottom,
            app,
        }
    }
    pub(super) fn rows(&self) -> usize {
        ((self.bottom - FIRST) / ROW).floor() as usize
    }
    pub(super) fn row(&self, i: usize) -> Rect {
        Rect::new(10., FIRST + i as f32 * ROW, LEFT - 21., ROW)
    }
    pub(super) fn widgets(&self) -> impl Iterator<Item = (Target, Rect)> {
        use Target::{Browse, Bypass, Favorite, Jog, Knob, Read};
        use rs_consolidated::{INPUT, OUTPUT};
        use rs_consolidated_catalog::Direction::{Next, Previous};
        let x = self.body.x;
        let w = self.root.w;
        [
            (Browse, Rect::new(12., TOP + 6., 38., 38.)),
            (
                Jog(Previous),
                Rect::new(x + if self.browse { 12. } else { 56. }, TOP + 6., 35., 38.),
            ),
            (
                Jog(Next),
                Rect::new(x + if self.browse { 49. } else { 93. }, TOP + 6., 35., 38.),
            ),
            (Favorite, Rect::new(w - 188., TOP + 6., 38., 38.)),
            (Read, Rect::new(w - 148., TOP + 6., 96., 38.)),
            (
                Target::Menu(Menu::Options),
                Rect::new(w - 50., TOP + 6., 38., 38.),
            ),
            (Knob(INPUT), Rect::new(w - 563., 7., 205., 50.)),
            (Knob(OUTPUT), Rect::new(w - 337., 7., 205., 50.)),
            (Bypass, Rect::new(w - 110., 15., 94., 34.)),
        ]
        .into_iter()
    }
    pub(super) fn sidebar(&self) -> [(Target, Rect); 5] {
        [
            (Target::Search, Rect::new(15., TOP + 53., LEFT - 63., 34.)),
            (Target::Clear, Rect::new(LEFT - 48., TOP + 53., 32., 34.)),
            (
                Target::Menu(Menu::Collection),
                Rect::new(54., TOP + 6., LEFT - 68., 38.),
            ),
            (
                Target::Menu(Menu::Category),
                Rect::new(14., TOP + 96., LEFT - 94., 36.),
            ),
            (Target::Order, Rect::new(LEFT - 80., TOP + 96., 65., 36.)),
        ]
    }
    pub(super) fn transport(&self) -> [(Target, Rect); 3] {
        let y = self.bottom + 5.;
        [
            (Target::Play, Rect::new(14., y, 82., 34.)),
            (Target::Input, Rect::new(108., y, 126., 34.)),
            (Target::Stop, Rect::new(246., y, 74., 34.)),
        ]
    }
    pub(super) fn mono(&self) -> Rect {
        Rect::new(self.root.w - 410., self.root.h - FOOT, 164., FOOT)
    }
    pub(super) fn menu_item(&self, menu: Menu, i: usize, count: usize) -> Rect {
        let (x, y, w) = match menu {
            Menu::Collection => (15., TOP + 46., LEFT - 30.),
            Menu::Category => (15., TOP + 132., LEFT - 30.),
            Menu::Options => (self.root.w - 270., TOP + 48., 255.),
            Menu::Choices(_) => (self.body.mid()[0] - 135., self.body.y + 16., 270.),
        };
        let rows = ((self.bottom - y - 12.) / 29.).floor().max(1.) as usize;
        let cols = count.div_ceil(rows).max(1);
        let x = (x.min(self.root.w - w * cols as f32 - 12.)).max(12.);
        Rect::new(
            x + (i / rows) as f32 * w,
            y + (i % rows) as f32 * 29.,
            w,
            29.,
        )
    }
    fn grid(&self, n: usize) -> (usize, f32, f32) {
        let columns = if n <= 6 {
            n.max(1)
        } else {
            n.div_ceil(2).min(7)
        };
        let pitch = ((self.body.w - 44.) / columns as f32).min(179.);
        let h = if n <= 6 { 162. } else { 126. };
        (columns, pitch, h)
    }
    pub(super) fn knob(&self, i: usize, n: usize) -> Rect {
        let (columns, pitch, h) = self.grid(n);
        let row = i / columns;
        let cells = (n - row * columns).min(columns);
        Rect::new(
            self.body.mid()[0] + (i % columns) as f32 * pitch - pitch * cells as f32 / 2.,
            self.body.y + 91. + row as f32 * h,
            pitch,
            h,
        )
    }
    pub(super) fn article(&self, n: usize) -> Rect {
        let (cols, _, h) = self.grid(n);
        let y = self.body.y + 98. + h * n.div_ceil(cols) as f32;
        Rect::new(
            self.body.x + 25.,
            y,
            self.body.w - 50.,
            self.bottom - y - 12.,
        )
    }
}

/// The baseline in the shared rsAirwindows dial, including the radius cap.
/// Give the value its own hit area even when a cell has spare height.
pub(super) fn value_y(area: Rect) -> f32 {
    let radius = (area.w * 0.34).min((area.h - 42.) * 0.45).min(40.);
    area.y + 41. + 1.55 * radius
}
