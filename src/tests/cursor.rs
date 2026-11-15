use std::fs;
use std::rc::Rc;
use std::time::Duration;

use niri_config::{Config, ModKey};
use smithay::backend::allocator::Fourcc;
use smithay::backend::input::{InputEvent, InputTime, KeyState};
use smithay::input::pointer::{
    CursorIcon, CursorImageAttributes, CursorImageStatus, CursorImageSurfaceData,
};
use smithay::output::Scale;
use smithay::utils::{Size, Transform};
use smithay::wayland::compositor::with_states;
use xshell::{Shell, TempDir};

use super::test_input_backend::{TestInputBackend, TestKeyboardKeyEvent};
use super::*;
use crate::cursor::CursorManager;
use crate::handlers::image_copy_capture::CursorCaptureGeometry;
use crate::render_helpers::render_to_vec;

// A theme with known resolutions, proportional hotspots, and detail only in its larger images.
fn cursor_theme(sizes: &[u32]) -> TempDir {
    let dir = Shell::new().unwrap().create_temp_dir().unwrap();
    fs::create_dir(dir.path().join("cursors")).unwrap();
    let mut data = Vec::new();
    let mut push = |value: u32| data.extend(value.to_le_bytes());
    for value in [0x72756358, 16, 0x10000, sizes.len() as u32] {
        push(value);
    }
    let mut offset = 16 + 12 * sizes.len() as u32;
    for &size in sizes {
        for value in [0xfffd0002, size, offset] {
            push(value);
        }
        offset += 36 + size * size * 4;
    }
    for &size in sizes {
        for value in [36, 0xfffd0002, size, 1, size, size, size / 4, size / 4, 0] {
            push(value);
        }
        for _ in 0..size {
            for x in 0..size {
                push(if size >= 96 && x >= size / 2 {
                    0xff00ff00
                } else {
                    0xff0000ff
                });
            }
        }
    }
    fs::write(dir.path().join("cursors/default"), data).unwrap();
    dir
}

#[test]
fn enlarged_theme_uses_sufficient_resolution_and_reuses_it_while_shrinking() {
    let dir = cursor_theme(&[24, 48, 64, 96, 192]);
    let theme = dir.path().to_str().unwrap();
    let manager = CursorManager::new(theme, 24);
    for (scale, resolution) in [(1, 96), (2, 192)] {
        let normal = manager.get_named_cursor(CursorIcon::Default, scale, 1.);
        let enlarged = manager.get_named_cursor(CursorIcon::Default, scale, 3.);
        let shrinking = manager.get_named_cursor(CursorIcon::Default, scale, 1.01);
        assert_eq!(enlarged.cursor.frames()[0].size, resolution);
        assert!(Rc::ptr_eq(&enlarged.cursor, &shrinking.cursor));
        assert_eq!(
            enlarged.size(&enlarged.cursor.frames()[0]),
            normal.size(&normal.cursor.frames()[0])
        );
    }

    let dir = cursor_theme(&[24]);
    let manager = CursorManager::new(dir.path().to_str().unwrap(), 24);
    let normal = manager.get_named_cursor(CursorIcon::Default, 1, 1.);
    let enlarged = manager.get_named_cursor(CursorIcon::Default, 1, 3.);
    assert!(Rc::ptr_eq(&normal.cursor, &enlarged.cursor));
}

#[test]
fn shake_to_enlarge_pointer_input() {
    for enabled in [false, true] {
        for absolute in [false, true] {
            let mut config = Config::default();
            config.cursor.shake_to_enlarge = enabled;
            let mut f = Fixture::with_config(config);
            f.add_output(1, (1920, 1080));
            let id = f.add_client();
            let pointer = f.client(id).state.virtual_pointer();
            pointer.motion_absolute(0, 500, 500, 1920, 1080);
            pointer.frame();
            f.roundtrip(id);

            for (i, delta) in [60., -60., 60., -60.].into_iter().enumerate() {
                if absolute {
                    let x = if i % 2 == 0 { 560 } else { 500 };
                    pointer.motion_absolute(i as u32, x, 500, 1920, 1080);
                } else {
                    pointer.motion(i as u32, delta, 0.);
                }
                pointer.frame();
            }
            f.roundtrip(id);

            let niri = f.niri();
            let now = niri.clock.now_unadjusted();
            assert_eq!(
                niri.cursor_manager.shake.scale(now, true),
                if enabled { 3. } else { 1. }
            );
        }
    }
}

#[test]
fn configured_mod_holds_enlarged_cursor_until_released() {
    for (mod_key, code) in [(ModKey::Super, 133u32), (ModKey::Alt, 64)] {
        for animate in [false, true] {
            let mut config = Config::default();
            config.cursor.shake_to_enlarge = true;
            config.input.mod_key = Some(mod_key);
            config.animations.off = !animate;
            let mut f = Fixture::with_config(config);
            f.add_output(1, (1920, 1080));
            let now = f.niri().clock.now_unadjusted();
            for delta in [60., -60., 60., -60.] {
                f.niri()
                    .cursor_manager
                    .shake
                    .motion((delta, 0.).into(), now);
            }

            for (elapsed, key_state) in [(500, KeyState::Pressed), (10000, KeyState::Released)] {
                f.niri()
                    .clock
                    .set_unadjusted(now + Duration::from_millis(elapsed));
                let state = f.niri_state();
                state.process_input_event(InputEvent::<TestInputBackend>::Keyboard {
                    event: TestKeyboardKeyEvent {
                        time: InputTime::from_micros(elapsed * 1000),
                        code: code.into(),
                        state: key_state,
                        count: 1,
                    },
                });
                state.refresh_and_flush_clients();
                assert_eq!(
                    state
                        .niri
                        .cursor_manager
                        .shake
                        .scale(now + Duration::from_secs(10), animate),
                    3.
                );
            }
            assert_eq!(
                f.niri()
                    .cursor_manager
                    .shake
                    .scale(now + Duration::from_millis(10800), animate),
                1.
            );
        }
    }
}

fn capture(f: &mut Fixture) -> CursorCaptureGeometry {
    let output = f.niri_output(1);
    let state = f.niri_state();
    state
        .backend
        .with_primary_renderer(|renderer| state.niri.render_cursor_for_capture(renderer, &output).1)
        .unwrap()
}

#[test]
fn egl_shake_preserves_hotspot_and_restores_size() {
    let dir = cursor_theme(&[24, 48, 64, 96, 192]);
    for scale in [1., 1.5, 2.] {
        let mut config = Config::parse_mem("cursor { shake-to-enlarge; }").unwrap();
        config.cursor.xcursor_theme = dir.path().to_str().unwrap().to_owned();
        let mut f = Fixture::with_config(config);
        f.niri_state().backend.headless().add_renderer().unwrap();
        f.add_output(1, (1920, 1080));
        f.niri_output(1)
            .change_current_state(None, None, Some(Scale::Fractional(scale)), None);
        let id = f.add_client();

        // Give the application-provided cursor a nonzero hotspot and a rectangular image.
        let client = f.client(id);
        let surface = client.state.create_surface();
        let viewport =
            client
                .state
                .viewporter
                .as_ref()
                .unwrap()
                .get_viewport(&surface, &client.qh, ());
        viewport.set_destination(24, 32);
        let buffer = client.state.spbm.as_ref().unwrap().create_u32_rgba_buffer(
            u32::MAX,
            u32::MAX,
            u32::MAX,
            u32::MAX,
            &client.qh,
            (),
        );
        surface.attach(Some(&buffer), 0, 0);
        surface.commit();
        f.roundtrip(id);
        let surface = f.niri().root_surface.keys().next().unwrap().clone();
        with_states(&surface, |states| {
            states.data_map.insert_if_missing(|| {
                CursorImageSurfaceData::new(CursorImageAttributes {
                    hotspot: (6, 8).into(),
                })
            });
        });

        for cursor in [
            CursorImageStatus::default_named(),
            CursorImageStatus::Surface(surface),
        ] {
            f.niri().cursor_manager.set_cursor_image(cursor);
            f.niri().cursor_manager.shake = Default::default();
            let normal = capture(&mut f);
            assert!(!normal.size.is_empty());

            let now = f.niri().clock.now_unadjusted();
            for delta in [60., -60., 60., -60.] {
                f.niri()
                    .cursor_manager
                    .shake
                    .motion((delta, 0.).into(), now);
            }
            let enlarged = capture(&mut f);
            assert_eq!(enlarged.size, normal.size * 3);
            assert_eq!(enlarged.hotspot, normal.hotspot.upscale(3));

            f.niri()
                .clock
                .set_unadjusted(now + Duration::from_millis(1300));
            let restored = capture(&mut f);
            assert_eq!(restored.size, normal.size);
            assert_eq!(restored.hotspot, normal.hotspot);
        }
    }
}

#[test]
fn egl_enlarged_cursor_renders_high_resolution_image_without_polluting_normal_cache() {
    let dir = cursor_theme(&[24, 64, 96]);
    let mut config = Config::parse_mem("cursor { shake-to-enlarge; }").unwrap();
    config.cursor.xcursor_theme = dir.path().to_str().unwrap().to_owned();
    let mut f = Fixture::with_config(config);
    f.niri_state().backend.headless().add_renderer().unwrap();
    f.add_output(1, (1920, 1080));

    let pixels = |f: &mut Fixture| {
        let output = f.niri_output(1);
        let state = f.niri_state();
        state
            .backend
            .with_primary_renderer(|renderer| {
                let (elements, geo) = state.niri.render_cursor_for_capture(renderer, &output);
                let size = Size::from((geo.size.w, geo.size.h));
                let pixels = render_to_vec(
                    renderer,
                    size,
                    1.0.into(),
                    Transform::Normal,
                    Fourcc::Argb8888,
                    elements.into_iter(),
                )
                .unwrap();
                (size, pixels)
            })
            .unwrap()
    };
    let (size, normal) = pixels(&mut f);
    assert_eq!(size, Size::from((24, 24)));
    assert!(normal
        .chunks_exact(4)
        .all(|pixel| pixel[1] == 0 && pixel[3] == 255));

    let now = f.niri().clock.now_unadjusted();
    for delta in [60., -60., 60., -60.] {
        f.niri()
            .cursor_manager
            .shake
            .motion((delta, 0.).into(), now);
    }
    let (size, enlarged) = pixels(&mut f);
    assert_eq!(size, Size::from((72, 72)));
    let left = (36 * 72 + 8) * 4;
    let right = (36 * 72 + 64) * 4;
    assert_eq!(enlarged[left + 1], 0);
    assert_eq!(&enlarged[right..right + 4], &[0, 255, 0, 255]);

    f.niri()
        .clock
        .set_unadjusted(now + Duration::from_millis(1300));
    let (size, restored) = pixels(&mut f);
    assert_eq!(size, Size::from((24, 24)));
    assert_eq!(restored, normal);
}
