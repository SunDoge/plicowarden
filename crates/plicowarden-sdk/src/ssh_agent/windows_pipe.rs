//! Windows OpenSSH uses a local, duplex byte pipe. The first instance must
//! acquire the name exclusively and every instance has a logon-specific DACL.
use super::{Endpoint, MAX_PENDING, RunningAgent};
use std::{
    io,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    path::Path,
    ptr,
};
use tokio::net::windows::named_pipe::{NamedPipeServer, ServerOptions};
use windows_sys::Win32::{
    Foundation::{ERROR_ACCESS_DENIED, ERROR_PIPE_BUSY, GENERIC_ALL},
    Security::{
        ACL_REVISION, AddAccessAllowedAce, GetTokenInformation, InitializeAcl,
        InitializeSecurityDescriptor, SECURITY_ATTRIBUTES, SECURITY_DESCRIPTOR,
        SECURITY_MAX_SID_SIZE, SetSecurityDescriptorDacl, TOKEN_GROUPS, TOKEN_QUERY, TokenLogonSid,
    },
    System::{
        Pipes::GetNamedPipeClientProcessId,
        SystemServices::SECURITY_DESCRIPTOR_REVISION,
        Threading::{GetCurrentProcess, OpenProcessToken},
    },
};

pub(super) const DEFAULT_PIPE: &str = r"\\.\pipe\openssh-ssh-agent";

fn create(path: &Path, first: bool) -> io::Result<NamedPipeServer> {
    let mut handle = ptr::null_mut();
    // SAFETY: the process pseudo-handle is valid and the successful call
    // transfers one owned token handle to us.
    let token = unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut handle) == 0 {
            return Err(io::Error::last_os_error());
        }
        OwnedHandle::from_raw_handle(handle)
    };

    // TokenLogonSid returns TOKEN_GROUPS with one SID in the same buffer.
    const TOKEN_BYTES: usize = size_of::<TOKEN_GROUPS>() + SECURITY_MAX_SID_SIZE as usize;
    let mut buffer = [0usize; TOKEN_BYTES.div_ceil(size_of::<usize>())];
    let mut written = 0;
    let mut acl_storage = [0u32; 32]; // ACL header, one access-allowed ACE and a maximum length SID
    let acl = acl_storage.as_mut_ptr().cast();
    let mut descriptor = SECURITY_DESCRIPTOR::default();
    let sd = ptr::from_mut(&mut descriptor).cast();
    // SAFETY: the aligned buffers are sized in bytes for their Win32 outputs.
    // The token buffer, ACL and absolute descriptor stay live until CreateNamedPipeW
    // has copied the security information. No pointers escape this function.
    unsafe {
        if GetTokenInformation(
            token.as_raw_handle(),
            TokenLogonSid,
            buffer.as_mut_ptr().cast(),
            size_of_val(&buffer) as u32,
            &mut written,
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }
        let groups = &*buffer.as_ptr().cast::<TOKEN_GROUPS>();
        if groups.GroupCount != 1 || groups.Groups[0].Sid.is_null() {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        if InitializeAcl(acl, size_of_val(&acl_storage) as u32, ACL_REVISION) == 0
            || AddAccessAllowedAce(acl, ACL_REVISION, GENERIC_ALL, groups.Groups[0].Sid) == 0
            || InitializeSecurityDescriptor(sd, SECURITY_DESCRIPTOR_REVISION) == 0
            || SetSecurityDescriptorDacl(sd, 1, acl, 0) == 0
        {
            return Err(io::Error::last_os_error());
        }
        let mut attributes = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: sd,
            bInheritHandle: 0,
        };
        ServerOptions::new()
            .first_pipe_instance(first)
            .reject_remote_clients(true)
            .create_with_security_attributes_raw(path, ptr::from_mut(&mut attributes).cast())
    }
}

pub(super) fn bind(path: &Path, endpoint: Endpoint) -> Result<RunningAgent, String> {
    let name = path
        .to_str()
        .and_then(|s| s.strip_prefix(r"\\.\pipe\"))
        .filter(|s| !s.is_empty() && !s.contains(['\\', '/', '\0']))
        .ok_or("A local SSH agent pipe name is required.")?;
    let path = std::path::PathBuf::from(format!(r"\\.\pipe\{name}"));
    let mut listener = create(&path, true).map_err(|error| match error.raw_os_error() {
        Some(code) if matches!(code as u32, ERROR_ACCESS_DENIED | ERROR_PIPE_BUSY) =>
            "Cannot claim the SSH pipe. Check the OpenSSH Authentication Agent service or another SSH agent.",
        _ => "Could not create a private Windows SSH agent pipe.",
    })?;
    let address = path.clone();
    let task = tokio::spawn(async move {
        let mut sessions = tokio::task::JoinSet::new();
        loop {
            tokio::select! {
                _ = sessions.join_next(), if !sessions.is_empty() => {}
                connected = listener.connect(), if sessions.len() < MAX_PENDING => {
                    // Keep ownership of the name even when a client exits early.
                    let next = match create(&address, false) {
                        Ok(next) => next,
                        Err(_) => {
                            let _ = listener.disconnect();
                            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                            continue;
                        }
                    };
                    let pipe = std::mem::replace(&mut listener, next);
                    if connected.is_err() { continue; }
                    let mut pid = 0;
                    // SAFETY: pipe owns a live connected pipe handle and pid is writable.
                    if unsafe { GetNamedPipeClientProcessId(pipe.as_raw_handle(), &mut pid) } == 0 {
                        continue;
                    }
                    let endpoint = endpoint.clone();
                    sessions.spawn(async move { endpoint.serve(pipe, Some(pid)).await; });
                }
            }
        }
    });
    Ok(RunningAgent { path, task })
}
