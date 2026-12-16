use std::{
    cell::{Cell, RefCell},
    collections::BTreeSet,
    ffi::c_void,
    rc::Rc,
};

use async_channel::{Receiver, Sender, bounded};
use gpui::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Shell::{
                DefSubclassProc, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_ERROR, NIIF_INFO,
                NIM_ADD, NIM_DELETE, NIM_MODIFY, NIN_BALLOONHIDE, NIN_BALLOONTIMEOUT,
                NIN_BALLOONUSERCLICK, NOTIFYICONDATAW, RemoveWindowSubclass, SetWindowSubclass,
                Shell_NotifyIconW,
            },
            WindowsAndMessaging::{
                IDI_APPLICATION, IsIconic, LoadIconW, SW_RESTORE, SetForegroundWindow, ShowWindow,
                WM_APP, WM_NCDESTROY,
            },
        },
    },
    core::PCWSTR,
};

const CALLBACK: u32 = WM_APP + 0x4D;
const SUBCLASS: usize = 0x4D56;

struct State {
    activate: Sender<()>,
    next_id: Cell<u32>,
    active: RefCell<BTreeSet<u32>>,
}

pub struct Notifications {
    hwnd: HWND,
    state: Rc<State>,
}

impl Notifications {
    pub fn install(window: &Window) -> Option<(Self, Receiver<()>)> {
        let handle = HasWindowHandle::window_handle(window).ok()?;
        let RawWindowHandle::Win32(handle) = handle.as_raw() else {
            return None;
        };
        let hwnd = HWND(handle.hwnd.get() as *mut c_void);
        let (send, receive) = bounded(1);
        let state = Rc::new(State {
            activate: send,
            next_id: Cell::new(1),
            active: RefCell::default(),
        });
        // The subclass owns a reference until WM_NCDESTROY.
        let subclass_state = Rc::into_raw(state.clone());
        if !unsafe { SetWindowSubclass(hwnd, Some(callback), SUBCLASS, subclass_state as usize) }
            .as_bool()
        {
            drop(unsafe { Rc::from_raw(subclass_state) });
            return None;
        }
        Some((Self { hwnd, state }, receive))
    }

    pub fn show(&self, success: bool, body: &str, language: crate::language::Language) -> bool {
        let id = self.state.next_id.get();
        self.state.next_id.set(id.wrapping_add(1).max(1));
        let mut icon = data(self.hwnd, id);
        icon.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        icon.uCallbackMessage = CALLBACK;
        let icon_handle = unsafe {
            GetModuleHandleW(None)
                .and_then(|module| LoadIconW(Some(module.into()), PCWSTR(1 as _)))
                .or_else(|_| LoadIconW(None, IDI_APPLICATION))
        };
        let Ok(handle) = icon_handle else {
            return false;
        };
        icon.hIcon = handle;
        copy_text(&mut icon.szTip, "MoonVault");
        if !unsafe { Shell_NotifyIconW(NIM_ADD, &icon) }.as_bool() {
            return false;
        }
        self.state.active.borrow_mut().insert(id);
        icon.uFlags = NIF_INFO;
        // Without NIIF_NOSOUND, Windows plays the notification sound when enabled.
        icon.dwInfoFlags = if success { NIIF_INFO } else { NIIF_ERROR };
        copy_text(
            &mut icon.szInfoTitle,
            if success {
                language.text("Download concluído", "Download complete")
            } else {
                language.text("Falha no download", "Download failed")
            },
        );
        copy_text(&mut icon.szInfo, body);
        if unsafe { Shell_NotifyIconW(NIM_MODIFY, &icon) }.as_bool() {
            true
        } else {
            remove(self.hwnd, &self.state, id);
            false
        }
    }
}

unsafe extern "system" fn callback(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _: usize,
    state: usize,
) -> LRESULT {
    if message == CALLBACK {
        // Calls into Windows can re-enter the subclass and destroy the window.
        let state = unsafe {
            let ptr = state as *const State;
            Rc::increment_strong_count(ptr);
            Rc::from_raw(ptr)
        };
        match lparam.0 as u32 {
            NIN_BALLOONUSERCLICK => {
                if unsafe { IsIconic(hwnd) }.as_bool() {
                    let _ = unsafe { ShowWindow(hwnd, SW_RESTORE) };
                }
                let _ = unsafe { SetForegroundWindow(hwnd) };
                let _ = state.activate.try_send(());
                remove(hwnd, &state, wparam.0 as u32);
            }
            NIN_BALLOONHIDE | NIN_BALLOONTIMEOUT => remove(hwnd, &state, wparam.0 as u32),
            _ => {}
        }
        return LRESULT(0);
    }
    if message == WM_NCDESTROY {
        let _ = unsafe { RemoveWindowSubclass(hwnd, Some(callback), SUBCLASS) };
        let state = unsafe { Rc::from_raw(state as *const State) };
        let icons = std::mem::take(&mut *state.active.borrow_mut());
        for id in icons {
            let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &data(hwnd, id)) };
        }
    }
    unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
}

fn data(hwnd: HWND, id: u32) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: id,
        ..Default::default()
    }
}

fn remove(hwnd: HWND, state: &State, id: u32) {
    if state.active.borrow_mut().remove(&id) {
        let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &data(hwnd, id)) };
    }
}

fn copy_text<const SIZE: usize>(buffer: &mut [u16; SIZE], text: &str) {
    let mut offset = 0;
    for ch in text.chars().take_while(|ch| *ch != '\0') {
        let length = ch.len_utf16();
        if offset + length >= SIZE {
            break;
        }
        ch.encode_utf16(&mut buffer[offset..offset + length]);
        offset += length;
    }
}
