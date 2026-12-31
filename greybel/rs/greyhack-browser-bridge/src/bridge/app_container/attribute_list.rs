#![allow(unsafe_code)]

use std::ffi::c_void;
use std::{io, ptr};

use windows_sys::Win32::System::Threading::{
    DeleteProcThreadAttributeList, InitializeProcThreadAttributeList, LPPROC_THREAD_ATTRIBUTE_LIST,
    UpdateProcThreadAttribute,
};

pub struct AttributeList {
    pub list: LPPROC_THREAD_ATTRIBUTE_LIST,
    _buffer: Vec<usize>,
}

impl AttributeList {
    pub fn new(count: u32) -> io::Result<Self> {
        let mut size = 0;

        // SAFETY: the first call only reports the size; the buffer is aligned and of that size.
        unsafe {
            InitializeProcThreadAttributeList(ptr::null_mut(), count, 0, &raw mut size);

            let mut buffer = vec![0_usize; size.div_ceil(size_of::<usize>())];
            let list = buffer.as_mut_ptr().cast();

            if InitializeProcThreadAttributeList(list, count, 0, &raw mut size) == 0 {
                return Err(io::Error::last_os_error());
            }

            Ok(Self {
                list,
                _buffer: buffer,
            })
        }
    }

    /// `value` must outlive the process creation.
    pub fn update(&self, attribute: usize, value: *mut c_void, size: usize) -> io::Result<()> {
        // SAFETY: the list is initialized and `value` points to `size` bytes.
        let status = unsafe {
            UpdateProcThreadAttribute(
                self.list,
                0,
                attribute,
                value,
                size,
                ptr::null_mut(),
                ptr::null(),
            )
        };

        if status == 0 {
            return Err(io::Error::last_os_error());
        }

        Ok(())
    }
}

impl Drop for AttributeList {
    fn drop(&mut self) {
        // SAFETY: the list was initialized.
        unsafe { DeleteProcThreadAttributeList(self.list) };
    }
}
