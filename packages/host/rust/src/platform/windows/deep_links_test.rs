use std::cell::RefCell;
use std::rc::Rc;

use ::windows::Win32::System::Registry::{HKEY_CURRENT_USER, RegDeleteTreeW};
use ::windows::core::HSTRING;

use super::*;

// contract: platform.windows.deep-links.later-start-delivers-its-address
#[test]
fn a_later_start_delivers_its_address_and_one_without_an_address_runs_on() {
    // The window belongs to the thread of the test, and a send to a window of the same thread runs its procedure at once.
    let id = format!("app.soksak.test.deeplinks.rust.{}", std::process::id());
    let scheme = "soksak-test-deeplinks-rust";
    let received = Rc::new(RefCell::new(Vec::<String>::new()));
    let sink = Rc::clone(&received);
    // The registry key of the scheme is removed also when a check fails, and the failure goes on after it.
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        assert!(
            running_window(&id)
                .expect("the deep link window search failed")
                .is_none(),
            "a window of {id} exists before the test"
        );
        assert_eq!(
            receive(
                &id,
                scheme,
                None,
                Box::new(move |url| sink.borrow_mut().push(url))
            ),
            Ok(DeepLinkStart::Received)
        );
        assert!(
            running_window(&id)
                .expect("the deep link window search failed")
                .is_some(),
            "the first start has no window"
        );
        assert_eq!(
            receive(&id, scheme, None, Box::new(|_| {})),
            Ok(DeepLinkStart::Elsewhere),
            "a later start without an address runs on"
        );
        assert_eq!(
            receive(
                &id,
                scheme,
                Some("soksak://core/open?path=%E6%B8%AC"),
                Box::new(|_| {})
            ),
            Ok(DeepLinkStart::Delivered),
            "a later start with an address delivers it and ends"
        );
    }));
    // SAFETY: the key path lives during the call.
    let deleted = unsafe {
        RegDeleteTreeW(
            HKEY_CURRENT_USER,
            &HSTRING::from(format!("Software\\Classes\\{scheme}")),
        )
    };
    if let Err(panic) = result {
        std::panic::resume_unwind(panic);
    }
    deleted.ok().expect("remove the test scheme");
    assert_eq!(*received.borrow(), ["soksak://core/open?path=%E6%B8%AC"]);
}

// contract: platform.windows.deep-links.later-start-delivers-its-address
#[test]
fn the_scheme_starts_the_program_with_the_address() {
    let scheme = "soksak-test-deeplinks-command";
    let registered = register_scheme(scheme);
    let program = std::env::current_exe().expect("program");
    let command = ::windows::Win32::System::Registry::RegGetValueW;
    let mut buffer = [0u16; 1024];
    let mut size = (buffer.len() * 2) as u32;
    // SAFETY: the buffer holds size bytes, and the names live during the call.
    let read = unsafe {
        command(
            HKEY_CURRENT_USER,
            &HSTRING::from(format!("Software\\Classes\\{scheme}\\shell\\open\\command")),
            None,
            ::windows::Win32::System::Registry::RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    // SAFETY: the key path lives during the call.
    let deleted = unsafe {
        RegDeleteTreeW(
            HKEY_CURRENT_USER,
            &HSTRING::from(format!("Software\\Classes\\{scheme}")),
        )
    };
    assert_eq!(registered, Ok(()));
    read.ok().expect("read the command");
    deleted.ok().expect("remove the test scheme");
    let text = String::from_utf16(&buffer[..size as usize / 2 - 1]).expect("UTF-16");
    assert_eq!(text, format!("\"{}\" \"%1\"", program.display()));
}

// An address that another process sent is delivered as its text, and units that are no UTF-16 text, a code unit without its pair,
// are refused with the reason, which the deep link window records.
// contract: platform.windows.deep-links.address-that-is-no-text-is-refused
#[test]
fn an_address_without_a_pair_of_a_code_unit_is_refused() {
    let text: Vec<u16> = "soksak://core/open?path=測😀".encode_utf16().collect();
    assert_eq!(
        address_of(&text),
        Ok("soksak://core/open?path=測😀".to_string())
    );
    let unpaired = [0x0073, 0xD83D, 0x0061];
    assert_eq!(
        address_of(&unpaired),
        Err(
            "an address of another process is no UTF-16 text: the code unit 0xd83d at 1 has no pair"
                .to_string()
        )
    );
}
