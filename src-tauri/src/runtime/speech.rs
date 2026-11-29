//! İngilizce sesli okuma: Windows'un yerleşik (SAPI) İngilizce sesi.
//!
//! WebView2 sadece "OneCore" seslerini görür; Türkçe Windows'ta orada çoğunlukla İngilizce ses yoktur ve metin Türkçe
//! sesle okunur. SAPI sesleri (ör. Zira) ise sistemde hazır gelir. COM nesnesi tek bir iş parçacığında yaşar.

use std::sync::OnceLock;
use std::sync::mpsc::{Receiver, Sender, channel};

use crate::error::{AppError, AppResult};

type Job = (String, Sender<Result<(), String>>);

static WORKER: OnceLock<Sender<Job>> = OnceLock::new();

/// Okumayı başlatır (beklemez); önceki okuma kesilir. Boş metin sadece keser.
pub fn speak_english(text: &str) -> AppResult<()> {
    let gone = || AppError::Other("speech worker".into());
    let worker = WORKER.get_or_init(|| {
        let (tx, rx) = channel();
        std::thread::spawn(move || run(&rx));
        tx
    });
    let (reply, answer) = channel();
    worker.send((text.to_owned(), reply)).map_err(|_| gone())?;
    answer.recv().map_err(|_| gone())?.map_err(AppError::Other)
}

#[cfg(windows)]
fn run(rx: &Receiver<Job>) {
    use windows::Win32::Media::Speech::{
        ISpVoice, SPF_ASYNC, SPF_IS_NOT_XML, SPF_PURGEBEFORESPEAK,
    };
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
    use windows::core::HSTRING;

    // SAFETY: bu iş parçacığı kendi COM dairesini açar ve süreç boyunca yaşar.
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let mut voice: Option<ISpVoice> = None;
    for (text, reply) in rx {
        if voice.is_none() {
            voice = english_voice();
        }
        let res = match &voice {
            None => Err("no English voice".to_owned()),
            Some(v) => {
                let flags = SPF_ASYNC.0 | SPF_PURGEBEFORESPEAK.0 | SPF_IS_NOT_XML.0;
                // SAFETY: nesne bu iş parçacığında oluşturuldu; metin çağrı boyunca yaşar (SAPI kopyalar).
                unsafe { v.Speak(&HSTRING::from(text), flags as u32, None) }
                    .map_err(|e| e.message())
            }
        };
        let _ = reply.send(res);
    }
}

/// İlk kurulu İngilizce ses: önce ABD, sonra İngiltere, sonra diğer İngilizceler.
#[cfg(windows)]
fn english_voice() -> Option<windows::Win32::Media::Speech::ISpVoice> {
    use windows::Win32::Media::Speech::{
        ISpObjectTokenCategory, ISpVoice, SPCAT_VOICES, SpObjectTokenCategory, SpVoice,
    };
    use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
    use windows::core::{HSTRING, PCWSTR};

    // SAFETY: COM bu iş parçacığında açık; dönen arayüzler sadece burada kullanılır.
    unsafe {
        let voice: ISpVoice = CoCreateInstance(&SpVoice, None, CLSCTX_ALL).ok()?;
        let cat: ISpObjectTokenCategory =
            CoCreateInstance(&SpObjectTokenCategory, None, CLSCTX_ALL).ok()?;
        cat.SetId(SPCAT_VOICES, false).ok()?;
        for lang in ["409", "809", "c09", "1009", "4009"] {
            let Ok(tokens) =
                cat.EnumTokens(&HSTRING::from(format!("Language={lang}")), PCWSTR::null())
            else {
                continue;
            };
            let mut token = None;
            if tokens.Next(1, &mut token, None).is_ok()
                && let Some(t) = token
                && voice.SetVoice(&t).is_ok()
            {
                return Some(voice);
            }
        }
        None
    }
}

#[cfg(not(windows))]
fn run(rx: &Receiver<Job>) {
    for (_, reply) in rx {
        let _ = reply.send(Err("no English voice".to_owned()));
    }
}

#[cfg(all(test, windows))]
mod tests {
    use windows::Win32::Media::Speech::{SPF_ASYNC, SPVOICESTATUS};
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
    use windows::core::w;

    /// Elle: `cargo test --lib speech -- --ignored --nocapture` (kurulu sese bağlı, ses çalar).
    #[test]
    #[ignore = "makinedeki sese bağlı ve ses çalar"]
    fn speaks_with_an_english_voice() {
        // SAFETY: test iş parçacığının kendi COM dairesi.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let v = super::english_voice().expect("English voice");
            let id = v.GetVoice().unwrap().GetId().unwrap().to_string().unwrap();
            println!("voice: {id}");
            v.Speak(w!("procrastinate"), SPF_ASYNC.0 as u32, None)
                .unwrap();
            let mut spoke = false;
            for i in 0..60 {
                std::thread::sleep(std::time::Duration::from_millis(50));
                let mut st = SPVOICESTATUS::default();
                v.GetStatus(&mut st, std::ptr::null_mut()).unwrap();
                if st.dwRunningState == 2 {
                    spoke = true;
                }
                if spoke && st.dwRunningState == 1 {
                    println!("finished after {} ms", i * 50);
                    break;
                }
            }
            assert!(spoke, "never started speaking");
        }
    }
}
