use std::sync::atomic::{AtomicU32, Ordering};

use hom_domain::ports::LiveGameTelemetryPort;
use hom_domain::{GameMode, LiveContext};
use serde::Deserialize;

/// Official GW2 MumbleLink shared-memory adapter.
///
/// Reads the local `MumbleLink` Windows file mapping exposed natively by Guild Wars 2.
/// 100% read-only and ToS-compliant (same official mechanism used by Blish HUD & TacO).
#[derive(Debug, Default)]
pub struct MumbleLinkAdapter {
    last_tick: AtomicU32,
    stale_reads: AtomicU32,
}

impl MumbleLinkAdapter {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

#[derive(Debug, Deserialize)]
struct MumbleIdentity {
    name: Option<String>,
    map_id: Option<u32>,
}

/// Classifies GW2's `map_type` + `map_id` into our domain [`GameMode`].
#[must_use]
fn classify_gw2_mode(map_type: u32, map_id: u32) -> GameMode {
    // GW2 MumbleLink map_type values:
    // 2 = PvP, 18 = PvP Lobby (Heart of the Mists)
    // 9..=15 = WvW maps (EBG, Borderlands, Obsidian Sanctum, Edge of the Mists, Armistice Bastion)
    match map_type {
        2 | 18 => GameMode::PvP,
        9..=15 => GameMode::WvW,
        _ => {
            // Mistlock Observatory & Fractal instances / Raid wings
            if map_id == 872 || (947..=960).contains(&map_id) {
                GameMode::Fractals
            } else if matches!(
                map_id,
                1062 | 1149 | 1156 | 1188 | 1264 | 1303 | 1323 | 1564
            ) {
                GameMode::Raids
            } else {
                GameMode::PvE
            }
        }
    }
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod windows_impl {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;

    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Memory::{
        FILE_MAP_READ, MapViewOfFile, OpenFileMappingW, UnmapViewOfFile,
    };

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct LinkedMem {
        pub ui_version: u32,
        pub ui_tick: u32,
        pub f_avatar_position: [f32; 3],
        pub f_avatar_front: [f32; 3],
        pub f_avatar_top: [f32; 3],
        pub name: [u16; 256],
        pub f_camera_position: [f32; 3],
        pub f_camera_front: [f32; 3],
        pub f_camera_top: [f32; 3],
        pub identity: [u16; 256],
        pub context_len: u32,
        pub context: [u8; 256],
        pub description: [u16; 2048],
    }

    pub fn read_raw_mumble_link() -> Option<LinkedMem> {
        let wide_name: Vec<u16> = OsStr::new("MumbleLink")
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();

        // SAFETY: Read-only Win32 shared memory mapping lookup for GW2's official MumbleLink.
        unsafe {
            let handle = OpenFileMappingW(FILE_MAP_READ, 0, wide_name.as_ptr());
            if handle.is_null() {
                return None;
            }
            let view = MapViewOfFile(handle, FILE_MAP_READ, 0, 0, size_of::<LinkedMem>());
            if view.Value.is_null() {
                CloseHandle(handle);
                return None;
            }
            let data = ptr::read_volatile(view.Value.cast::<LinkedMem>());
            UnmapViewOfFile(view);
            CloseHandle(handle);
            Some(data)
        }
    }

    pub fn utf16_to_string(buf: &[u16]) -> String {
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..end])
    }
}

impl LiveGameTelemetryPort for MumbleLinkAdapter {
    fn read_live_context(&self) -> LiveContext {
        #[cfg(windows)]
        {
            let Some(raw) = windows_impl::read_raw_mumble_link() else {
                return LiveContext::disconnected();
            };

            let app_name = windows_impl::utf16_to_string(&raw.name);
            if app_name != "Guild Wars 2" || raw.ui_version != 2 {
                return LiveContext::disconnected();
            }

            let prev_tick = self.last_tick.swap(raw.ui_tick, Ordering::Relaxed);
            let stale = if raw.ui_tick > 0 && raw.ui_tick == prev_tick {
                self.stale_reads.fetch_add(1, Ordering::Relaxed) + 1
            } else {
                self.stale_reads.store(0, Ordering::Relaxed);
                0
            };
            let game_running = raw.ui_tick > 0 && stale < 5;

            let identity_str = windows_impl::utf16_to_string(&raw.identity);
            let identity = serde_json::from_str::<MumbleIdentity>(&identity_str).ok();

            let ctx = &raw.context;
            let map_id_ctx = u32::from_le_bytes([ctx[28], ctx[29], ctx[30], ctx[31]]);
            let map_type = u32::from_le_bytes([ctx[32], ctx[33], ctx[34], ctx[35]]);
            let ui_state = u32::from_le_bytes([ctx[44], ctx[45], ctx[46], ctx[47]]);

            let map_id = identity
                .as_ref()
                .and_then(|i| i.map_id)
                .filter(|&id| id > 0)
                .or(if map_id_ctx > 0 { Some(map_id_ctx) } else { None });

            let current_mode = map_id.map(|id| classify_gw2_mode(map_type, id));
            let in_combat = (ui_state & 0x40) != 0;

            LiveContext {
                game_running,
                character_name: identity.and_then(|i| i.name),
                map_id,
                current_mode,
                in_combat,
                tick: raw.ui_tick,
            }
        }

        #[cfg(not(windows))]
        {
            let _ = &self.last_tick;
            LiveContext::disconnected()
        }
    }
}
