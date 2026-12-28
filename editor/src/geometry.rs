//! Logical coordinates shared by painting, pointer hit testing and keyboard navigation.
use airwindows_editor::{Canvas, Rect};
use airwindows_manual::{Collection, Direction};
use rs_consolidated::EditorSize;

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
pub(super) const BAR: f32 = 54.;
pub(super) const ROW: f32 = 31.;
pub(super) const FIRST: f32 = BAR + 88.;
pub(super) const FOOT: f32 = 34.;

pub(super) struct Geometry {
    pub root: Rect,
    pub browse: bool,
    pub rail: f32,
    pub body: Rect,
    pub bottom: f32,
    pub app: bool,
}

impl Geometry {
    pub(super) fn new(size: EditorSize, browse: bool, app: bool) -> Self {
        let w = size.width.max(1) as f32;
        let h = size.height.max(1) as f32;
        // Reflow at native text size until the controls need scaling.
        // Keep the existing zoom for larger saved windows.
        let scale = (w / 1024.)
            .min(h / EditorSize::MIN.height as f32)
            .min(1.)
            .max((w / 1200.).min(h / 750.));
        let root = Rect::new(0., 0., w / scale, h / scale);
        let rail = (root.w / 4.).min(300.);
        let x = if browse { rail } else { 0. };
        let bottom = root.h - FOOT - if app { 44. } else { 0. };
        let body = Rect::new(x, BAR, root.w - x, bottom - BAR);
        Self {
            root,
            rail,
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
        Rect::new(10., FIRST + i as f32 * ROW, self.rail - 21., ROW)
    }
    pub(super) fn widgets(&self) -> impl Iterator<Item = (Target, Rect)> {
        use Target::{Browse, Bypass, Favorite, Jog, Knob, Read};
        use airwindows_manual::Direction::{Next, Previous};
        use rs_consolidated::{INPUT, OUTPUT};
        let nav = if self.browse { self.rail + 8. } else { 54. };
        // Keep the complete effect name available at the narrowest size.
        // On wider desks spend some of the extra width on the level meters.
        let w = self.root.w;
        let trim = (142. + (self.body.w - 900.) * 0.25).clamp(124., 205.);
        let compact = w < 1120.;
        let gap = if compact { 10. } else { 18. };
        let bypass = if compact {
            Rect::new(w - 128., 10., 74., 34.)
        } else {
            Rect::new(w - 146., 10., 86., 34.)
        };
        let output = bypass.x - gap - trim;
        let input = output - gap - trim;
        let guide = if compact { 68. } else { 92. };
        let favorite = input - guide - 40. - if compact { 6. } else { 12. };
        let action = |left, width| Rect::new(left, 7., width, BAR - 14.);
        [
            (Browse, action(8., 40.)),
            (Jog(Previous), action(nav, 34.)),
            (Jog(Next), action(nav + 34., 34.)),
            (Target::Search, action(nav + 76., favorite - 76. - nav)),
            (Favorite, action(favorite, 40.)),
            (Read, action(favorite + 40., guide)),
            (Knob(INPUT), Rect::new(input, 2., trim, BAR - 4.)),
            (Knob(OUTPUT), Rect::new(output, 2., trim, BAR - 4.)),
            (Bypass, bypass),
            (Target::Menu(Menu::Options), action(w - 50., 40.)),
        ]
        .into_iter()
    }
    pub(super) fn sidebar(&self) -> [(Target, Rect); 5] {
        [
            (
                Target::Search,
                Rect::new(15., BAR + 6., self.rail - 63., 34.),
            ),
            (
                Target::Clear,
                Rect::new(self.rail - 48., BAR + 6., 32., 34.),
            ),
            (
                Target::Menu(Menu::Collection),
                Rect::new(54., 7., self.rail - 68., BAR - 14.),
            ),
            (
                Target::Menu(Menu::Category),
                Rect::new(14., BAR + 46., self.rail - 94., 36.),
            ),
            (
                Target::Order,
                Rect::new(self.rail - 80., BAR + 46., 65., 36.),
            ),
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
        Rect::new(self.root.w - 452., self.root.h - FOOT, 164., FOOT)
    }
    pub(super) fn menu_item(&self, menu: Menu, i: usize, count: usize, controls: usize) -> Rect {
        let (x, y, w) = match menu {
            Menu::Collection => (15., BAR - 2., self.rail - 30.),
            Menu::Category => (15., BAR + 84., self.rail - 30.),
            Menu::Options => (self.root.w - 270., BAR - 2., 255.),
            Menu::Choices(index) => {
                // Anchor short lists to the control. Shift long lists upward
                // before flowing them into columns above the transport.
                let [x, y] = Canvas::dial_value_center(self.knob(index, controls));
                let last_top = self.bottom - 12. - 29. * count as f32;
                (x - 135., (y + 16.).min(last_top).max(BAR + 8.), 270.)
            }
        };
        let rows = ((self.bottom - y - 12.) / 29.).floor().max(1.) as usize;
        let cols = count.div_ceil(rows).max(1);
        let w = w.min((self.root.w - 24.) / cols as f32);
        let x = (x.min(self.root.w - w * cols as f32 - 12.)).max(12.);
        Rect::new(
            x + (i / rows) as f32 * w,
            y + (i % rows) as f32 * 29.,
            w,
            29.,
        )
    }
    fn grid(&self, n: usize) -> (usize, f32, f32, f32) {
        let columns = if n <= 6 {
            n.max(1)
        } else {
            n.div_ceil(2).min(7)
        };
        let pitch = ((self.body.w - 44.) / columns as f32).min(179.);
        let h = if n <= 6 { 162. } else { 126. };
        // Center the summary and dials as one group. The space above the
        // first row holds a wrapped description and an offline warning.
        let top = self.body.mid()[1] + (72. - h * n.div_ceil(columns) as f32) * 0.5;
        (columns, pitch, h, top)
    }
    pub(super) fn summary_y(&self, n: usize) -> f32 {
        self.grid(n).3 - 44.
    }
    pub(super) fn knob(&self, i: usize, n: usize) -> Rect {
        let (columns, pitch, h, top) = self.grid(n);
        let row = i / columns;
        let cells = (n - row * columns).min(columns);
        Rect::new(
            self.body.mid()[0] + (i % columns) as f32 * pitch - pitch * cells as f32 / 2.,
            top + row as f32 * h,
            pitch,
            h,
        )
    }
    pub(super) fn article(&self) -> Rect {
        Rect::new(
            self.body.x + 25.,
            self.body.y + 6.,
            self.body.w - 50.,
            self.body.h - 12.,
        )
    }
}
