use eframe::egui::{Context, Event, Id, MouseWheelSource, MouseWheelUnit, RawInput, TouchPhase};

// Integrate each notch independently. New events never restart a previous animation.
const DISTANCE: f32 = 96.;
const SECONDS: f32 = 0.165;
#[derive(Clone, Default)]
struct Wheel {
    pending: f32,
    pulses: Vec<(f32, f32)>,
}
impl Wheel {
    fn collect(&mut self, input: &mut RawInput) {
        input.events.retain(|event| match event {
            Event::MouseWheel {
                unit: MouseWheelUnit::Line,
                delta,
                source,
                modifiers,
                phase: TouchPhase::Move,
                ..
            } if *source != MouseWheelSource::Trackpad
                && modifiers.is_none()
                && delta.x == 0.
                && delta.y != 0. =>
            {
                if self.pending * delta.y < 0.
                    || self.pulses.last().is_some_and(|(d, _)| d * delta.y < 0.)
                {
                    *self = Self::default();
                }
                self.pending += delta.y * DISTANCE;
                false
            }
            Event::PointerGone
            | Event::PointerButton { pressed: true, .. }
            | Event::MouseWheel { .. }
            | Event::WindowFocused(false) => {
                *self = Self::default();
                true
            }
            _ => true,
        });
    }
    fn advance(&mut self, dt: f32, reduced: bool) -> f32 {
        if self.pending != 0. {
            self.pulses.push((std::mem::take(&mut self.pending), 0.));
        }
        // Fast initial response with continuous deceleration, independent of refresh rate.
        let curve = |x: f32| x * (1. + x * (1. - x));
        let mut delta = 0.;
        self.pulses.retain_mut(|(distance, age)| {
            let t = if reduced {
                1.
            } else {
                (*age + dt / SECONDS).min(1.)
            };
            delta += *distance * (curve(t) - curve(*age));
            *age = t;
            t < 1.
        });
        delta
    }
}
fn key() -> Id {
    Id::unique("aster_wheel_motion")
}
pub(super) fn collect(ctx: &Context, input: &mut RawInput, enabled: bool) {
    ctx.data_mut(|data| {
        if !enabled || !input.focused {
            data.remove::<Wheel>(key());
            return;
        }
        let wheel = data.get_temp_mut_or_default::<Wheel>(key());
        wheel.collect(input);
    });
}
pub(super) fn apply(ctx: &Context, reduced: bool) {
    if ctx.current_pass_index() != 0 {
        return;
    }
    let dt = ctx.input(|i| i.stable_dt.clamp(0.001, 0.05));
    let (delta, active) = ctx.data_mut(|d| {
        let wheel = d.get_temp_mut_or_default::<Wheel>(key());
        (wheel.advance(dt, reduced), !wheel.pulses.is_empty())
    });
    if delta != 0. {
        ctx.input_mut(|i| i.smooth_scroll_delta.y += delta);
    }
    if active {
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Modifiers, vec2};
    fn notch(input: &mut RawInput, y: f32, modifiers: Modifiers) {
        input.events.push(Event::MouseWheel {
            unit: MouseWheelUnit::Line,
            source: MouseWheelSource::Unknown,
            phase: TouchPhase::Move,
            modifiers,
            delta: vec2(0., y),
        });
    }
    #[test]
    fn distance_is_consistent_across_frame_rates() {
        for hz in [30, 60, 120, 144] {
            let mut wheel = Wheel::default();
            let mut total = 0.;
            for frame in 0..hz {
                if frame < 3 {
                    wheel.pending = -DISTANCE;
                }
                total += wheel.advance(1. / hz as f32, false);
            }
            assert!((total + 3. * DISTANCE).abs() < 0.001);
            assert!(wheel.pulses.is_empty());
        }
    }
    #[test]
    fn reversal_cancels_tail_and_zoom_is_untouched() {
        let mut wheel = Wheel::default();
        let mut input = RawInput::default();
        notch(&mut input, 1., Modifiers::NONE);
        wheel.collect(&mut input);
        assert!(input.events.is_empty());
        assert!(wheel.advance(0.016, false) > 0.);
        notch(&mut input, -1., Modifiers::NONE);
        wheel.collect(&mut input);
        assert_eq!(wheel.advance(0.016, true), -DISTANCE);
        notch(&mut input, 1., Modifiers::CTRL);
        wheel.collect(&mut input);
        assert_eq!(input.events.len(), 1);
        assert_eq!(wheel.advance(0.016, false), 0.);
    }

    #[test]
    fn scroll_area_moves_over_several_frames_and_stops() {
        use eframe::egui::{Rect, ScrollArea, pos2};
        let ctx = Context::default();
        let mut offsets = Vec::new();
        for frame in 0..24 {
            let mut input = RawInput {
                time: Some(frame as f64 / 60.),
                screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(640., 360.))),
                ..Default::default()
            };
            input.events.push(Event::PointerMoved(pos2(100., 100.)));
            if frame == 2 {
                notch(&mut input, -1., Modifiers::NONE);
            }
            collect(&ctx, &mut input, true);
            let mut y = 0.;
            let mut out = ctx.run_ui(input, |ui| {
                apply(ui.ctx(), false);
                y = ScrollArea::vertical()
                    .show(ui, |ui| ui.set_min_size(vec2(500., 2000.)))
                    .state
                    .offset()
                    .y;
            });
            out.textures_delta.clear();
            offsets.push(y);
        }
        assert!(offsets[3] > 0. && offsets[3] < DISTANCE, "{offsets:?}");
        assert!(offsets.windows(2).all(|a| a[1] >= a[0]));
        assert!((offsets[23] - DISTANCE).abs() < 1., "{offsets:?}");
        assert_eq!(offsets[22], offsets[23]);
    }
}
