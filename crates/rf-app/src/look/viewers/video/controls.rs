//! The video player's own controls, over the picture: the timeline (with the time and the picture under the pointer), the volume,
//! the play buttons, the menu (speed, repeat, the default app) and full screen; and its keys.
//!
//! Where Windows draws the video (Media Foundation) its window lies over ours: `holes` says which parts to cut out of it.

use super::*;

/// The bar without the shade above it.
pub(super) const BAR_H: f32 = 78.0;
const SHADE_H: f32 = 48.0;
const MENU: (f32, f32) = (312.0, 212.0);
/// The hint over the timeline: its time alone, and the box its picture fits in.
const TIME_HINT: (f32, f32) = (64.0, 26.0);
const THUMB: (f32, f32) = (176.0, 110.0);
const SPEEDS: [f32; 6] = [0.5, 0.75, 1.0, 1.25, 1.5, 2.0];
/// What an arrow key and a wheel notch change the volume by.
const VOLUME_STEP: f32 = 0.05;
const FLASH: Duration = Duration::from_millis(600);

/// The volume slider is being dragged.
struct VolumeDrag;

/// What the middle of the picture says for a moment.
#[derive(Clone, PartialEq)]
pub(super) enum Flash {
    Icon(L),
    Text(SharedString),
}

/// The picture shown over the timeline: read by a decoder of its own, so that the one that plays is never sent elsewhere.
#[derive(Default)]
pub(super) struct Thumb {
    media: Option<rf_player::Media>,
    pub(super) image: Option<Arc<RenderImage>>,
    /// The one before: its texture may still be on screen.
    pub(super) previous: Option<Arc<RenderImage>>,
    /// The step of the timeline `image` shows, and the one asked for.
    at: Option<i64>,
    want: Option<i64>,
    busy: bool,
    failed: bool,
    _task: Option<Task<()>>,
}

/// The length of one step of the pictures over the timeline, in seconds.
fn thumb_step(duration: f64) -> f64 {
    (duration / 200.0).clamp(0.5, 10.0)
}

/// `w` × `h` made to fit `into`, its shape kept.
fn fit((w, h): (f32, f32), into: (f32, f32)) -> (f32, f32) {
    let k = (into.0 / w.max(1.0)).min(into.1 / h.max(1.0));
    ((w * k).round().max(2.0), (h * k).round().max(2.0))
}

/// Left edge of something `w` wide centred on `x`, kept inside `0..=room`.
fn centred(x: f32, w: f32, room: f32) -> f32 {
    (x - w / 2.0).clamp(8.0, (room - w - 8.0).max(8.0))
}

fn speed_text(s: f32) -> String {
    format!("{s}×")
}

/// Whether the video Windows plays has come to its end, told from what it reports now and then (`near`: it played its last second
/// when last asked). It says nothing itself, and goes back to the start a moment before it says it stopped. A pause in the last
/// second is not the end.
pub(super) fn played_out(near: &mut bool, now: Option<rf_win::preview_host::MediaState>) -> bool {
    let Some(n) = now.filter(|n| n.duration > 0.0) else { return false };
    let at_edge = n.position <= 0.0 || n.position >= n.duration - 0.1;
    if n.playing {
        *near = n.position > n.duration - 1.0 || (*near && at_edge);
        return false;
    }
    at_edge && std::mem::take(near)
}

impl MediaView {
    /// (playing, position, duration, fraction) as the controls show them: where the pointer is while the timeline is dragged,
    /// the target after a jump until the player is there.
    fn on_show(&self) -> (bool, f64, f64, f64) {
        let (playing, pos, dur) = self.play_state();
        let reported = if dur > 0.0 { (pos / dur).clamp(0.0, 1.0) } else { 0.0 };
        let held = self.seek_hold.filter(|(f, at)| at.elapsed() < SEEK_HOLD && (reported - f).abs() > 0.01).map(|(f, _)| f);
        let shown = self.scrub.or(held).unwrap_or(reported);
        let pos = if self.scrub.is_some() || held.is_some() { shown * dur } else { pos };
        // (paused only for the drag: the button keeps saying what happens when it ends)
        (playing || self.scrub_resume, pos, dur, shown)
    }

    /// Whether the controls may go away now.
    pub(super) fn may_hide(&self) -> bool {
        self.video && !self.hovered_controls && !self.menu && !self.volume_drag && self.scrub.is_none() && self.play_state().0
    }

    fn flash(&mut self, what: Flash) {
        self.flash = Some(what);
        self.flash_gen += 1;
    }

    pub(super) fn set_muted(&mut self, on: bool, cx: &mut Context<Self>) {
        self.muted = on;
        if let Some(p) = &mut self.player {
            p.set_mute(on);
        }
        if let Some(rd) = &self.rd {
            rd.set_muted(on);
        }
        self.push_mf_sound();
        cx.notify();
    }

    fn set_looping(&mut self, on: bool, cx: &mut Context<Self>) {
        self.looping = on;
        if let Some(p) = &mut self.player {
            p.set_loop(on);
        }
        if let Some(rd) = &self.rd {
            rd.set_looping(on);
        }
        crate::look::config::update(cx, |s| s.look_loop = on);
        cx.notify();
    }

    fn set_speed(&mut self, speed: f32, cx: &mut Context<Self>) {
        self.speed = speed;
        if let Some(p) = &mut self.player {
            p.set_speed(f64::from(speed));
        }
        if self.mf {
            rf_win::sta::run_preview(move |_| rf_win::preview_host::media_set_speed(speed));
        }
        cx.notify();
    }

    /// The slider is pressed or dragged at `x` (window). Written to the settings file when it is let go, not at every pixel.
    fn drag_volume(&mut self, x: Pixels, b: Bounds<Pixels>, cx: &mut Context<Self>) {
        self.volume_drag = true;
        self.apply_volume(f32::from(x - b.origin.x) / f32::from(b.size.width).max(1.0), cx);
    }

    fn end_volume_drag(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.volume_drag) {
            let v = self.volume;
            crate::look::config::update(cx, |s| s.look_volume = v);
            self.arm_hide(cx);
        }
    }

    /// The wheel or a key: `by` more, said over the picture.
    pub(super) fn step_volume(&mut self, by: f32, cx: &mut Context<Self>) {
        self.set_volume(self.volume + by, cx);
        self.flash(Flash::Text(format!("{:.0} %", self.volume * 100.0).into()));
        self.show_controls(cx);
    }

    /// Play / pause asked for on the picture or by a key: its icon shows over the picture.
    pub(super) fn toggle_play_shown(&mut self, cx: &mut Context<Self>) {
        self.flash(Flash::Icon(if self.on_show().0 { L::Pause } else { L::Play }));
        self.toggle_play(cx);
        self.show_controls(cx);
    }

    fn open_in_default_app(&mut self, cx: &mut Context<Self>) {
        if self.play_state().0 {
            self.toggle_play(cx);
        }
        self.menu = false;
        let p = self.path.clone();
        rf_win::sta::run(move |_| {
            if let Err(e) = rf_win::openrules::open(&p) {
                log::warn!("look open: {e:#}");
            }
        });
        cx.notify();
    }

    /// The player's keys; false for one that is not its own (the arrows left and right step through the folder).
    pub(super) fn key(&mut self, key: &str, mods: &Modifiers, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.video || self.failed.is_some() || mods.control || mods.alt || mods.platform {
            return false;
        }
        match (mods.shift, key) {
            (false, "space" | "k") => self.toggle_play_shown(cx),
            (false, "j") => self.jump_shown(-10.0, cx),
            (false, "l") => self.jump_shown(10.0, cx),
            (true, "left") => self.jump_shown(-5.0, cx),
            (true, "right") => self.jump_shown(5.0, cx),
            (false, "home") => {
                self.seek_fraction(0.0);
                self.show_controls(cx);
            }
            (false, "up") => self.step_volume(VOLUME_STEP, cx),
            (false, "down") => self.step_volume(-VOLUME_STEP, cx),
            (false, "m") => {
                self.set_muted(!self.muted, cx);
                self.flash(Flash::Icon(if self.muted { L::VolumeX } else { L::Volume2 }));
                self.show_controls(cx);
            }
            (false, "f") => window.toggle_fullscreen(),
            // out of the menu, then out of full screen, and only then out of the preview
            (false, "escape") if self.menu => self.menu = false,
            (false, "escape") if window.is_fullscreen() => window.toggle_fullscreen(),
            _ => return false,
        }
        cx.notify();
        true
    }

    fn jump_shown(&mut self, by: f64, cx: &mut Context<Self>) {
        self.jump_by(by, cx);
        self.flash(Flash::Text(format!("{by:+} s").into()));
        self.show_controls(cx);
    }

    /// The pointer is at `f` of the timeline: its time shows there, and its picture once read.
    fn hover_timeline(&mut self, f: f32, cx: &mut Context<Self>) {
        let f = f.clamp(0.0, 1.0);
        self.hover = Some(f);
        cx.notify();
        let dur = self.play_state().2;
        if self.player.is_none() || self.thumb.failed || dur <= 0.0 || crate::look::stream::parse(&self.path).is_some() {
            return;
        }
        self.thumb.want = Some((f64::from(f) * dur / thumb_step(dur)) as i64);
        if !self.thumb.busy {
            self.thumb.busy = true;
            self.read_thumbs(dur, cx);
        }
    }

    /// Reads the picture asked for, one at a time and the latest only, until it is the one on show.
    fn read_thumbs(&mut self, dur: f64, cx: &mut Context<Self>) {
        let step = thumb_step(dur);
        self.thumb._task = Some(cx.spawn(async move |this, cx| {
            loop {
                let job = this.update(cx, |v, _| {
                    let want = v.thumb.want.filter(|w| v.thumb.at != Some(*w));
                    v.thumb.busy = want.is_some();
                    let (w, h) = fit(v.dims, THUMB);
                    // (twice the size: sharp at 150 % and 200 % too)
                    want.map(|k| (k, v.thumb.media.clone(), v.path.clone(), (w * 2.0) as u32, (h * 2.0) as u32))
                });
                let Ok(Some((key, media, path, w, h))) = job else { break };
                let at = ((key as f64 + 0.5) * step).min((dur - 0.1).max(0.0));
                let read = cx
                    .background_spawn(async move {
                        let media = match media {
                            Some(m) => m,
                            None => rf_player::open(&path)?,
                        };
                        let data = rf_player::to_bgra(&media.frame_at(at)?, w, h);
                        anyhow::Ok((media, data))
                    })
                    .await;
                let on = this.update(cx, |v, cx| match read {
                    Ok((media, data)) => {
                        v.thumb.media = Some(media);
                        v.thumb.at = Some(key);
                        if let Some(old) = v.thumb.previous.take() {
                            cx.drop_image(old, None);
                        }
                        v.thumb.previous = std::mem::replace(&mut v.thumb.image, bgra_image(w, h, data));
                        cx.notify();
                        true
                    }
                    Err(e) => {
                        log::info!("look: no pictures for the timeline of {}: {e:#}", v.path.display());
                        (v.thumb.failed, v.thumb.busy) = (true, false);
                        false
                    }
                });
                if !on.unwrap_or(false) {
                    break;
                }
            }
        }));
    }

    /// The parts of the view (its own coordinates: x, y, width, height) the controls take, for the video's own window.
    pub(super) fn holes(&self, (aw, ah): (f32, f32)) -> Vec<[f32; 4]> {
        if !self.controls {
            return Vec::new();
        }
        let mut v = vec![[0.0, ah - BAR_H, aw, BAR_H]];
        if self.menu {
            v.push([aw - MENU.0 - 12.0, ah - BAR_H - MENU.1 - 8.0, MENU.0, MENU.1]);
        } else if let Some(x) = self.hover_x() {
            v.push([centred(x, TIME_HINT.0, aw), ah - BAR_H - TIME_HINT.1 - 4.0, TIME_HINT.0, TIME_HINT.1]);
        }
        v
    }

    /// Where the pointer is on the timeline, from the view's left edge.
    fn hover_x(&self) -> Option<f32> {
        let (f, bar, area) = (self.hover?, self.bar.get()?, self.area.get()?);
        Some(f32::from(bar.origin.x - area.origin.x) + f * f32::from(bar.size.width))
    }

    /// Everything that lies over the picture of a view `aw` × `ah`.
    pub(super) fn render_over(&self, (aw, ah): (f32, f32), window: &Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut over = Vec::new();
        if let Some(f) = self.flash.clone().filter(|_| !self.mf && !self.rd_mode) {
            over.push(self.render_flash(f));
        }
        if !self.controls {
            return over;
        }
        // where another window draws the picture nothing of it is seen behind the bar: a plain one, without the shade
        let own_window = self.mf || self.rd_mode;
        over.push(
            div()
                .absolute()
                .left_0()
                .right_0()
                .bottom_0()
                .map(|d| match own_window {
                    true => d.bg(rgb(0x101012)),
                    false => d
                        .pt(px(SHADE_H))
                        .bg(linear_gradient(0., linear_color_stop(hsla(0., 0., 0., 0.82), 0.), linear_color_stop(hsla(0., 0., 0., 0.0), 1.))),
                })
                .child(self.render_bar(aw, window, cx))
                .into_any_element(),
        );
        if self.menu {
            over.push(self.render_menu(ah, cx));
        } else if let Some(x) = self.hover_x() {
            over.push(self.render_hint(x, aw, own_window));
        }
        over
    }

    fn render_flash(&self, what: Flash) -> AnyElement {
        let sign = div()
            .min_w(px(72.))
            .h(px(72.))
            .px_4()
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(hsla(0., 0., 0., 0.55))
            .text_color(white())
            .text_size(px(20.))
            .map(|d| match what {
                Flash::Icon(i) => d.child(Icon::new(i).size(px(30.)).text_color(white())),
                Flash::Text(t) => d.child(t),
            });
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .child(sign)
            // (stays for the first half, then goes)
            .with_animation(("look-flash", self.flash_gen), Animation::new(FLASH), |d, t| d.opacity(((1.0 - t) * 2.0).min(1.0)))
            .into_any_element()
    }

    /// The time under the pointer, and the picture there.
    fn render_hint(&self, x: f32, aw: f32, own_window: bool) -> AnyElement {
        let dur = self.play_state().2;
        let time = clock(f64::from(self.hover.unwrap_or(0.0)) * dur);
        let picture = self.thumb.image.clone().filter(|_| !own_window);
        let (w, h) = match &picture {
            Some(_) => {
                let (w, h) = fit(self.dims, THUMB);
                (w.max(TIME_HINT.0), h + TIME_HINT.1)
            }
            None => TIME_HINT,
        };
        v_flex()
            .absolute()
            .left(px(centred(x, w, aw)))
            .bottom(px(BAR_H + 4.0))
            .w(px(w))
            .h(px(h))
            .rounded(px(8.))
            .overflow_hidden()
            .bg(rgb(0x1c1c1f))
            .text_color(white())
            .text_xs()
            .when(!own_window, |d| d.shadow_lg())
            .when_some(picture, |d, i| d.child(gpui::img(i).w_full().flex_1().min_h_0().object_fit(ObjectFit::Contain)))
            .child(div().h(px(TIME_HINT.1)).flex_shrink_0().flex().items_center().justify_center().child(time))
            .into_any_element()
    }

    fn render_bar(&self, aw: f32, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let (playing, pos, dur, shown) = self.on_show();
        // what gives way in a narrow window, first to last: the 10 s buttons, the slider, the files beside this one
        let (jumps, slider, files) = (aw >= 660.0, aw >= 540.0, aw >= 380.0);
        let fg: Hsla = white().into();
        let tip = |text: &str, key: &str| -> SharedString { if key.is_empty() { text.to_string() } else { format!("{text} ({key})") }.into() };
        let btn = |id: &'static str, icon: L, tip: SharedString| {
            div()
                .id(id)
                .size(px(34.))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .cursor_pointer()
                .hover(|s| s.bg(hsla(0., 0., 1., 0.16)))
                .active(|s| s.bg(hsla(0., 0., 1., 0.24)))
                .child(Icon::new(icon).size(icon::LG).text_color(fg))
                .tooltip(move |_, cx| rf_ui::tooltip::text(&tip, cx))
        };
        let ten = |d: Stateful<Div>| d.relative().child(div().absolute().inset_0().flex().items_center().justify_center().text_size(px(7.)).child("10"));
        let left = h_flex()
            .flex_1()
            .min_w_0()
            .gap_1()
            .items_center()
            .child(
                btn(
                    "media-mute",
                    match self.volume {
                        _ if self.muted => L::VolumeX,
                        v if v <= 0.0 => L::VolumeX,
                        v if v < 0.5 => L::Volume1,
                        _ => L::Volume2,
                    },
                    tip(if self.muted { t!("Sesi aç") } else { t!("Sessize al") }, "M"),
                )
                .on_click(cx.listener(|v, _, _, cx| v.set_muted(!v.muted, cx))),
            )
            .when(slider, |d| d.child(self.render_volume(cx)))
            .child(
                div()
                    .pl_2()
                    .whitespace_nowrap()
                    .child(clock(pos))
                    .child(div().text_color(hsla(0., 0., 1., 0.6)).child(format!(" / {}", clock(dur))))
                    .flex(),
            );
        let middle = h_flex()
            .flex_shrink_0()
            .gap_1()
            .items_center()
            .when(files, |d| d.child(btn("media-prev", L::SkipBack, tip(t!("Önceki"), "←")).on_click(|_, _, _| crate::look::app::step(false))))
            .when(jumps, |d| d.child(ten(btn("media-back", L::RotateCcw, tip(t!("10 saniye geri"), "J"))).on_click(cx.listener(|v, _, _, cx| v.jump_by(-10.0, cx)))))
            .child(
                div()
                    .id("media-play")
                    .size(px(40.))
                    .mx_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .cursor_pointer()
                    .bg(white())
                    .hover(|s| s.opacity(0.88))
                    .child(Icon::new(if playing { L::Pause } else { L::Play }).size(icon::LG).text_color(rgb(0x101012)))
                    .on_click(cx.listener(|v, _, _, cx| {
                        v.toggle_play(cx);
                        v.arm_hide(cx);
                    })),
            )
            .when(jumps, |d| d.child(ten(btn("media-fwd", L::RotateCw, tip(t!("10 saniye ileri"), "L"))).on_click(cx.listener(|v, _, _, cx| v.jump_by(10.0, cx)))))
            .when(files, |d| d.child(btn("media-next", L::SkipForward, tip(t!("Sonraki"), "→")).on_click(|_, _, _| crate::look::app::step(true))));
        let full = window.is_fullscreen();
        let right = h_flex()
            .flex_1()
            .min_w_0()
            .gap_1()
            .items_center()
            .justify_end()
            .when(self.speed != 1.0, |d| d.child(div().px_2().py_0p5().rounded(px(6.)).bg(hsla(0., 0., 1., 0.16)).child(speed_text(self.speed))))
            .when(!self.rd_mode, |d| {
                d.child(
                    btn("media-menu", L::Settings, tip(t!("Ayarlar"), "")).when(self.menu, |d| d.bg(hsla(0., 0., 1., 0.2))).on_click(cx.listener(|v, _, _, cx| {
                        v.menu = !v.menu;
                        v.arm_hide(cx);
                        cx.notify();
                    })),
                )
            })
            .child(
                btn("media-full", if full { L::Minimize2 } else { L::Maximize }, tip(if full { t!("Tam ekrandan çık") } else { t!("Tam ekran") }, "F"))
                    .on_click(cx.listener(|_, _, window, _| window.toggle_fullscreen())),
            );
        v_flex()
            .id("look-media-controls")
            .w_full()
            .h(px(BAR_H))
            .px_4()
            .text_color(fg)
            .text_xs()
            .on_hover(cx.listener(|v, h: &bool, _, cx| {
                v.hovered_controls = *h;
                // (a pointer that leaves the window from here sends nothing more)
                if !*h {
                    v.arm_hide(cx);
                }
            }))
            // A press on the controls stops here. The picture behind them toggles play on every
            // press: reaching it, a click on the pause button paused on the press and played
            // again on the release, and the loop and mute buttons paused the video too.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(self.render_timeline(shown as f32, cx))
            .child(h_flex().w_full().h(px(46.)).items_center().child(left).child(middle).child(right))
            .into_any_element()
    }

    fn render_timeline(&self, shown: f32, cx: &mut Context<Self>) -> AnyElement {
        let accent = cx.global::<rf_ui::Theme>().accent;
        let scrubbing = self.scrub.is_some();
        let thick = scrubbing || self.hover.is_some();
        let bar = self.bar.clone();
        let at = |x: Pixels, b: Bounds<Pixels>| f32::from(x - b.origin.x) / f32::from(b.size.width).max(1.0);
        let line = |w: f32, c: Hsla| div().absolute().left_0().top_0().h_full().w(relative(w)).rounded_full().bg(c);
        div()
            .id("media-seek")
            .relative()
            .w_full()
            .h(px(24.))
            .flex()
            .items_center()
            .cursor_pointer()
            .child({
                let bar = bar.clone();
                canvas(move |b, _, _| bar.set(Some(b)), |_, _, _, _| {}).absolute().size_full()
            })
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(px(if thick { 6. } else { 4. }))
                    .rounded_full()
                    .bg(hsla(0., 0., 1., 0.26))
                    .when_some(self.hover, |d, h| d.child(line(h, hsla(0., 0., 1., 0.3))))
                    .child(line(shown, accent))
                    // the handle: there while the pointer is on the timeline or drags it
                    .when(thick, |d| d.child(div().absolute().top(px(-4.)).left(relative(shown)).ml(px(-7.)).size(px(14.)).rounded_full().bg(white()).shadow_sm())),
            )
            .on_mouse_move(cx.listener({
                let bar = bar.clone();
                move |v, ev: &MouseMoveEvent, _, cx| {
                    if let Some(b) = bar.get() {
                        v.hover_timeline(at(ev.position.x, b), cx);
                    }
                }
            }))
            .on_hover(cx.listener(|v, h: &bool, _, cx| {
                if !*h && v.scrub.is_none() {
                    v.hover = None;
                    cx.notify();
                }
            }))
            .on_mouse_down(MouseButton::Left, cx.listener(move |v, ev: &MouseDownEvent, _, cx| {
                v.menu = false;
                if let Some(b) = bar.get() {
                    v.scrub_to(f64::from(at(ev.position.x, b)), cx);
                }
                cx.stop_propagation();
            }))
            // dragging: the moves keep coming when the pointer leaves the thin bar (and
            // the window); the button going up anywhere ends it
            .on_drag(SeekDrag, |_, _, _, cx| cx.new(|_| SeekGhost))
            .on_drag_move(cx.listener(move |v, ev: &DragMoveEvent<SeekDrag>, _, cx| {
                if v.scrub.is_none() {
                    return;
                }
                if ev.event.pressed_button != Some(MouseButton::Left) {
                    v.end_scrub(cx);
                    return;
                }
                let f = at(ev.event.position.x, ev.bounds);
                v.hover_timeline(f, cx);
                v.scrub_to(f64::from(f), cx);
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|v, _: &MouseUpEvent, _, cx| v.end_scrub(cx)))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|v, _: &MouseUpEvent, _, cx| {
                if v.scrub.is_some() {
                    v.hover = None;
                }
                v.end_scrub(cx);
            }))
            .into_any_element()
    }

    fn render_volume(&self, cx: &mut Context<Self>) -> AnyElement {
        let bar = self.volume_bar.clone();
        let shown = if self.muted { 0.0 } else { self.volume };
        div()
            .id("media-volume")
            .group("media-volume")
            .relative()
            .w(px(92.))
            .h(px(24.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .cursor_pointer()
            .child({
                let bar = bar.clone();
                canvas(move |b, _, _| bar.set(Some(b)), |_, _, _, _| {}).absolute().size_full()
            })
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(px(4.))
                    .rounded_full()
                    .bg(hsla(0., 0., 1., 0.26))
                    .child(div().h_full().w(relative(shown)).rounded_full().bg(white()))
                    .child(div().absolute().top(px(-4.)).left(relative(shown)).ml(px(-6.)).size(px(12.)).rounded_full().bg(white()).shadow_sm()),
            )
            .on_mouse_down(MouseButton::Left, cx.listener(move |v, ev: &MouseDownEvent, _, cx| {
                if let Some(b) = bar.get() {
                    v.drag_volume(ev.position.x, b, cx);
                }
                cx.stop_propagation();
            }))
            .on_drag(VolumeDrag, |_, _, _, cx| cx.new(|_| SeekGhost))
            .on_drag_move(cx.listener(|v, ev: &DragMoveEvent<VolumeDrag>, _, cx| {
                if !v.volume_drag {
                    return;
                }
                if ev.event.pressed_button != Some(MouseButton::Left) {
                    v.end_volume_drag(cx);
                    return;
                }
                v.drag_volume(ev.event.position.x, ev.bounds, cx);
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|v, _: &MouseUpEvent, _, cx| v.end_volume_drag(cx)))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|v, _: &MouseUpEvent, _, cx| v.end_volume_drag(cx)))
            .into_any_element()
    }

    /// The menu over the right end of the bar, exactly [`MENU`] in size (the video's own window is cut out by it).
    fn render_menu(&self, ah: f32, cx: &mut Context<Self>) -> AnyElement {
        let accent = cx.global::<rf_ui::Theme>().accent;
        let quiet = hsla(0., 0., 1., 0.62);
        let row = |id: &'static str, icon: L, text: &str| {
            h_flex()
                .id(id)
                .w_full()
                .h(px(36.))
                .px_2()
                .gap_3()
                .items_center()
                .rounded(px(7.))
                .cursor_pointer()
                .hover(|s| s.bg(hsla(0., 0., 1., 0.1)))
                .child(Icon::new(icon).size(icon::MD).text_color(white()))
                .child(div().flex_1().min_w_0().truncate().child(text.to_string()))
        };
        let on = self.looping;
        let switch = div()
            .w(px(36.))
            .h(px(20.))
            .p(px(3.))
            .flex()
            .rounded_full()
            .map(|d| if on { d.bg(accent).justify_end() } else { d.bg(hsla(0., 0., 1., 0.28)) })
            .child(div().size(px(14.)).rounded_full().bg(white()));
        let speeds = SPEEDS.iter().enumerate().map(|(i, &s)| {
            let now = self.speed == s;
            div()
                .id(("media-speed", i))
                .flex_1()
                .h(px(30.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(7.))
                .cursor_pointer()
                .map(|d| if now { d.bg(accent) } else { d.bg(hsla(0., 0., 1., 0.08)).hover(|s| s.bg(hsla(0., 0., 1., 0.18))) })
                .child(speed_text(s))
                .on_click(cx.listener(move |v, _, _, cx| v.set_speed(s, cx)))
        });
        v_flex()
            .id("media-menu-card")
            .absolute()
            .right(px(12.))
            .bottom(px(BAR_H + 8.0))
            .w(px(MENU.0))
            .h(px(MENU.1.min(ah - BAR_H - 16.0).max(60.0)))
            .p_3()
            .gap_1()
            .overflow_hidden()
            .rounded(px(12.))
            .border_1()
            .border_color(hsla(0., 0., 1., 0.12))
            .bg(rgb(0x1c1c1f))
            .text_color(white())
            .text_sm()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(div().px_2().text_xs().text_color(quiet).child(t!("Oynatma hızı")))
            .child(h_flex().w_full().py_1().gap_1().text_xs().children(speeds))
            .child(row("media-loop", L::Repeat, t!("Videoyu yinele")).child(switch).on_click(cx.listener(|v, _, _, cx| v.set_looping(!v.looping, cx))))
            .child(row("media-default", L::ExternalLink, t!("Varsayılan uygulamada aç")).on_click(cx.listener(|v, _, _, cx| v.open_in_default_app(cx))))
            .child(div().px_2().pt_1().text_size(px(11.)).text_color(quiet).child(t!("K oynat · J L 10 sn · ↑ ↓ ses · M sessiz · F tam ekran")))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    // (not `super::*`: with it comes gpui's own `test`)
    use super::{THUMB, centred, fit, played_out, thumb_step};
    use rf_win::preview_host::MediaState;

    #[test]
    fn the_end_of_a_windows_video_is_told_from_a_pause() {
        let at = |playing, position| Some(MediaState { playing, position, duration: 60.0 });
        // what each look finds, and whether the last of them is the end
        let ends = |looks: &[Option<MediaState>]| {
            let mut near = false;
            looks.iter().map(|s| played_out(&mut near, *s)).last().unwrap()
        };
        assert!(ends(&[at(true, 59.8), at(false, 60.0)]));
        assert!(ends(&[at(true, 59.5), at(false, 0.0)]), "back at the start");
        assert!(ends(&[at(true, 59.5), at(true, 0.0), at(false, 0.0)]), "back at the start before it says so");
        assert!(!ends(&[at(true, 59.5), at(false, 0.0), at(false, 0.0)]), "told once");
        assert!(!ends(&[at(true, 59.5), at(false, 59.6)]), "paused in the last second");
        assert!(!ends(&[at(true, 59.5), at(true, 20.0), at(false, 0.0)]), "sent back, then stopped");
        assert!(!ends(&[at(true, 20.0), at(false, 0.0)]), "stopped in the middle");
        assert!(!ends(&[None, at(false, 0.0)]));
    }

    #[test]
    fn hints_stay_inside_and_pictures_keep_their_shape() {
        assert_eq!(centred(5.0, 64.0, 800.0), 8.0);
        assert_eq!(centred(795.0, 64.0, 800.0), 728.0);
        assert_eq!(centred(400.0, 64.0, 800.0), 368.0);
        assert_eq!(fit((1920.0, 1080.0), THUMB), (176.0, 99.0));
        assert_eq!(fit((1080.0, 1920.0), THUMB), (62.0, 110.0));
        assert_eq!(thumb_step(30.0), 0.5);
        assert_eq!(thumb_step(7200.0), 10.0);
    }
}
