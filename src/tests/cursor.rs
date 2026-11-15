use std::fs;
use std::rc::Rc;

use smithay::input::pointer::CursorIcon;
use xshell::{Shell, TempDir};

use crate::cursor::CursorManager;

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
