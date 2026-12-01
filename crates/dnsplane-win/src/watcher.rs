use anyhow::{Result, bail};
use std::ffi::c_void;
use std::sync::Arc;
use tokio::sync::broadcast;
use windows_sys::Win32::Foundation::{HANDLE, NO_ERROR};
use windows_sys::Win32::NetworkManagement::IpHelper::{
    CancelMibChangeNotify2, MIB_IPINTERFACE_ROW, MIB_NOTIFICATION_TYPE, NotifyIpInterfaceChange,
};
use windows_sys::Win32::Networking::WinSock::AF_UNSPEC;

#[derive(Debug, Clone)]
pub struct NetworkChangeEvent {
    pub notification_type: i32,
}

struct CallbackCtx {
    tx: broadcast::Sender<NetworkChangeEvent>,
}

unsafe extern "system" fn on_ip_interface_change(
    caller_context: *const c_void,
    _row: *const MIB_IPINTERFACE_ROW,
    notification_type: MIB_NOTIFICATION_TYPE,
) {
    if caller_context.is_null() {
        return;
    }
    let ctx = unsafe { &*(caller_context as *const CallbackCtx) };
    let _ = ctx.tx.send(NetworkChangeEvent {
        notification_type,
    });
}

/// Push-driven Windows IP interface change listener (`NotifyIpInterfaceChange`, 0% idle CPU).
pub struct NetworkChangeHandle {
    handle: HANDLE,
    ctx_ptr: *mut CallbackCtx,
    tx: Arc<broadcast::Sender<NetworkChangeEvent>>,
}

unsafe impl Send for NetworkChangeHandle {}
unsafe impl Sync for NetworkChangeHandle {}

impl NetworkChangeHandle {
    pub fn subscribe(&self) -> broadcast::Receiver<NetworkChangeEvent> {
        self.tx.subscribe()
    }
}

impl Drop for NetworkChangeHandle {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe {
                let _ = CancelMibChangeNotify2(self.handle);
            }
            self.handle = std::ptr::null_mut();
        }
        if !self.ctx_ptr.is_null() {
            unsafe {
                drop(Box::from_raw(self.ctx_ptr));
            }
            self.ctx_ptr = std::ptr::null_mut();
        }
    }
}

pub fn start_network_watcher() -> Result<NetworkChangeHandle> {
    let (tx, _) = broadcast::channel(32);
    let tx_arc = Arc::new(tx.clone());
    let ctx = Box::new(CallbackCtx { tx });
    let ctx_ptr = Box::into_raw(ctx);
    let mut handle: HANDLE = std::ptr::null_mut();

    let status = unsafe {
        NotifyIpInterfaceChange(
            AF_UNSPEC,
            Some(on_ip_interface_change),
            ctx_ptr as *const c_void,
            0, // initial_notification = FALSE
            &mut handle,
        )
    };

    if status != NO_ERROR {
        unsafe {
            drop(Box::from_raw(ctx_ptr));
        }
        bail!("NotifyIpInterfaceChange failed with Win32 error {status}");
    }

    Ok(NetworkChangeHandle {
        handle,
        ctx_ptr,
        tx: tx_arc,
    })
}
