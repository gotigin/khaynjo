//! The face of this page's account control: the word ("Login" / "Account"),
//! the visitor's initials, or the visitor's profile photo — exactly one.
//!
//! Rule (owner, 2026-12-13): a signed-in visitor who has a profile photo sees
//! the photo. Initials are only for a visitor without one, or whose photo
//! cannot be drawn.
//!
//! The photo is drawn by this page, in the control's own place, *instead of*
//! the text control. It is never an HTML element over the canvas and never
//! laid over the text: the fixed avatar float of 2026-12-09 sat on the
//! initials and covered "Get it free" and the GitHub mark, and was removed
//! on 2026-12-10. `Face` cannot say "text and photo", and the tests below
//! hold every site's paint code to that.
//!
//! How the photo gets here (no web-sys on this side): auth-nav.js cuts the
//! photo to a small round PNG, keeps it as a `blob:` URL of this page and
//! writes `ap=<that URL>` into the hash, or `ap=0` when there is no photo to
//! draw after all. This page reads the segment, takes it out of the address
//! again (`hash_without_photo`) and fetches the PNG. Only a `blob:` URL is
//! ever fetched: one can only be made by a script of this page, so a link
//! cannot make the page fetch anything.
//!
//! Own copy in every site (no shared crate).

/// What an `ap=` segment in the hash says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PhotoSignal {
    /// No usable `ap=` segment: nothing new.
    Unchanged,
    /// `ap=0`: the visitor has no photo this page can draw.
    NoPhoto,
    /// `ap=<blob: URL>`: a round PNG of the visitor's photo.
    Png(String),
}

/// What the caller does after `AuthFace::take`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Next {
    Nothing,
    /// Fetch this PNG, then call `photo_fetched`.
    Fetch(String),
    /// Drop the photo (texture and any request under way).
    Forget,
}

/// The one face the account control shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Face {
    /// Not signed in: the control's own word.
    SignedOut,
    /// Signed in, no photo to draw: the visitor's initials.
    Initials(String),
    /// Signed in and the photo is on its way from this page's own memory (a
    /// frame or two): its place stays empty. Not the initials — those are
    /// for a visitor without a photo.
    PhotoComing,
    /// Signed in: the profile photo.
    Photo,
}

impl Face {
    /// The text control's text, or `None` while the photo's place is shown
    /// in its stead (the text control is then hidden, not emptied).
    pub fn text<'a>(&'a self, signed_out: &'a str) -> Option<&'a str> {
        match self {
            Face::SignedOut => Some(signed_out),
            Face::Initials(initials) => Some(initials.as_str()),
            Face::PhotoComing | Face::Photo => None,
        }
    }

    /// The photo's place is shown (in the text control's stead).
    pub fn photo_place(&self) -> bool {
        matches!(self, Face::PhotoComing | Face::Photo)
    }

    /// The photo itself is drawn in its place.
    pub fn photo(&self) -> bool {
        matches!(self, Face::Photo)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Load {
    #[default]
    NoPhoto,
    Coming,
    Drawn,
    Failed,
}

/// Who the page scripts say is signed in, and how far their photo is.
#[derive(Debug, Default)]
pub struct AuthFace {
    initials: Option<String>,
    png: Option<String>,
    load: Load,
}

impl AuthFace {
    /// Take what the hash says now: `initials` from `auth=`, `photo` from
    /// `ap=` (`photo_signal`).
    pub fn take(&mut self, initials: Option<String>, photo: PhotoSignal) -> Next {
        let signed_out_now = self.initials.is_some() && initials.is_none();
        self.initials = initials;
        match photo {
            PhotoSignal::NoPhoto => self.forget_photo(),
            PhotoSignal::Png(url) => {
                if self.png.as_deref() == Some(url.as_str()) {
                    return Next::Nothing; // this very photo: drawn, coming or failed
                }
                self.png = Some(url.clone());
                // A photo already drawn stays until its replacement is in.
                if self.load != Load::Drawn {
                    self.load = Load::Coming;
                }
                Next::Fetch(url)
            }
            PhotoSignal::Unchanged if signed_out_now => self.forget_photo(),
            PhotoSignal::Unchanged => Next::Nothing,
        }
    }

    fn forget_photo(&mut self) -> Next {
        let had = self.png.is_some() || self.load != Load::NoPhoto;
        self.png = None;
        self.load = Load::NoPhoto;
        if had { Next::Forget } else { Next::Nothing }
    }

    /// The fetch `take` asked for ended: `drawn` when the PNG is in the image.
    pub fn photo_fetched(&mut self, drawn: bool) {
        if drawn {
            self.load = Load::Drawn;
        } else if self.load == Load::Coming {
            self.load = Load::Failed; // an earlier photo, if drawn, stays
        }
    }

    pub fn signed_in(&self) -> bool {
        self.initials.is_some()
    }

    pub fn face(&self) -> Face {
        let Some(initials) = &self.initials else {
            return Face::SignedOut;
        };
        match self.load {
            Load::Drawn => Face::Photo,
            Load::Coming => Face::PhotoComing,
            Load::NoPhoto | Load::Failed => Face::Initials(initials.clone()),
        }
    }
}

fn segments(hash: &str) -> impl Iterator<Item = &str> {
    hash.trim_start_matches('#')
        .split('&')
        .map(str::trim)
        .filter(|part| !part.is_empty())
}

fn photo_value(part: &str) -> Option<&str> {
    let (key, value) = part.split_once('=')?;
    key.eq_ignore_ascii_case("ap").then_some(value)
}

/// `%XX` → byte. A `blob:` URL is plain ASCII, so nothing else is needed.
fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = |c: u8| (c as char).to_digit(16).map(|d| d as u8);
            if let (Some(hi), Some(lo)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The `ap=` segment of `hash` (the last one, if a link carries several).
pub fn photo_signal(hash: &str) -> PhotoSignal {
    let Some(raw) = segments(hash).filter_map(photo_value).last() else {
        return PhotoSignal::Unchanged;
    };
    let value = percent_decode(raw);
    if value == "0" {
        return PhotoSignal::NoPhoto;
    }
    let plain = value.len() <= 256 && value.bytes().all(|b| b.is_ascii_graphic());
    if plain && value.len() > "blob:".len() && value.starts_with("blob:") {
        PhotoSignal::Png(value)
    } else {
        PhotoSignal::Unchanged // not from auth-nav.js: never fetched
    }
}

/// `hash` without its `ap=` segments, when it has any — the address to put
/// back once the segment is read, so it is neither kept, shared nor reloaded
/// (a `blob:` URL dies with the page that made it).
pub fn hash_without_photo(hash: &str) -> Option<String> {
    if !segments(hash).any(|part| photo_value(part).is_some()) {
        return None;
    }
    let kept: Vec<&str> = segments(hash)
        .filter(|part| photo_value(part).is_none())
        .collect();
    Some(if kept.is_empty() {
        String::new()
    } else {
        format!("#{}", kept.join("&"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLOB: &str = "blob:https://example.test/0a1b2c3d-0000-4000-8000-000000000001";
    const BLOB_2: &str = "blob:https://example.test/0a1b2c3d-0000-4000-8000-000000000002";

    fn png(url: &str) -> PhotoSignal {
        PhotoSignal::Png(url.to_string())
    }

    fn initials() -> Option<String> {
        Some("MB".to_string())
    }

    /// Every face a control can be given, by walking the state it comes from.
    fn every_face() -> Vec<Face> {
        let mut faces = Vec::new();
        let mut auth = AuthFace::default();
        faces.push(auth.face());
        auth.take(initials(), PhotoSignal::Unchanged);
        faces.push(auth.face());
        auth.take(initials(), png(BLOB));
        faces.push(auth.face());
        auth.photo_fetched(true);
        faces.push(auth.face());
        let mut failed = AuthFace::default();
        failed.take(initials(), png(BLOB));
        failed.photo_fetched(false);
        faces.push(failed.face());
        faces
    }

    #[test]
    fn a_face_is_text_or_the_photo_place_never_both() {
        let faces = every_face();
        for wanted in [Face::SignedOut, Face::PhotoComing, Face::Photo] {
            assert!(faces.contains(&wanted), "{wanted:?} not reached");
        }
        assert!(faces.contains(&Face::Initials("MB".into())));
        for face in faces {
            let text = face.text("Login");
            // The regression of 2026-12-09: the picture over the initials.
            assert_ne!(text.is_some(), face.photo_place(), "{face:?}");
            // The photo is only ever drawn in its own place.
            assert!(!face.photo() || face.photo_place(), "{face:?}");
        }
    }

    #[test]
    fn initials_only_without_a_photo() {
        let mut auth = AuthFace::default();
        assert_eq!(auth.face(), Face::SignedOut);
        assert_eq!(auth.face().text("Login"), Some("Login"));

        assert_eq!(auth.take(initials(), PhotoSignal::Unchanged), Next::Nothing);
        assert!(auth.signed_in());
        assert_eq!(auth.face(), Face::Initials("MB".into()));
        assert_eq!(auth.face().text("Login"), Some("MB"));

        // The photo is announced: the initials go at once, before it is in.
        assert_eq!(auth.take(initials(), png(BLOB)), Next::Fetch(BLOB.into()));
        assert_eq!(auth.face(), Face::PhotoComing);
        assert_eq!(auth.face().text("Login"), None);
        auth.photo_fetched(true);
        assert_eq!(auth.face(), Face::Photo);
        assert_eq!(auth.face().text("Login"), None);

        // The address no longer carries `ap=`: the photo stays.
        assert_eq!(auth.take(initials(), PhotoSignal::Unchanged), Next::Nothing);
        assert_eq!(auth.face(), Face::Photo);
        // The same photo announced again (page shown from the back cache).
        assert_eq!(auth.take(initials(), png(BLOB)), Next::Nothing);
        assert_eq!(auth.face(), Face::Photo);
    }

    #[test]
    fn a_photo_that_cannot_be_drawn_falls_back_to_initials() {
        let mut auth = AuthFace::default();
        assert_eq!(auth.take(initials(), png(BLOB)), Next::Fetch(BLOB.into()));
        auth.photo_fetched(false);
        assert_eq!(auth.face(), Face::Initials("MB".into()));
        // Not fetched over and over.
        assert_eq!(auth.take(initials(), png(BLOB)), Next::Nothing);
        assert_eq!(auth.face(), Face::Initials("MB".into()));
        // The script found there is no photo after all.
        let mut auth = AuthFace::default();
        auth.take(initials(), png(BLOB));
        auth.photo_fetched(true);
        assert_eq!(auth.take(initials(), PhotoSignal::NoPhoto), Next::Forget);
        assert_eq!(auth.face(), Face::Initials("MB".into()));
        assert_eq!(auth.take(initials(), PhotoSignal::NoPhoto), Next::Nothing);
    }

    #[test]
    fn a_new_photo_replaces_the_drawn_one_without_a_gap() {
        let mut auth = AuthFace::default();
        auth.take(initials(), png(BLOB));
        auth.photo_fetched(true);
        assert_eq!(auth.take(initials(), png(BLOB_2)), Next::Fetch(BLOB_2.into()));
        assert_eq!(auth.face(), Face::Photo, "the first photo stays meanwhile");
        auth.photo_fetched(false);
        assert_eq!(auth.face(), Face::Photo, "and when the second cannot be drawn");
        auth.photo_fetched(true);
        assert_eq!(auth.face(), Face::Photo);
    }

    #[test]
    fn signing_out_forgets_the_photo() {
        let mut auth = AuthFace::default();
        auth.take(initials(), png(BLOB));
        auth.photo_fetched(true);
        assert_eq!(auth.take(None, PhotoSignal::Unchanged), Next::Forget);
        assert!(!auth.signed_in());
        assert_eq!(auth.face(), Face::SignedOut);
        // The next visitor on this page has no photo: initials, not the old photo.
        assert_eq!(auth.take(Some("ZK".into()), PhotoSignal::Unchanged), Next::Nothing);
        assert_eq!(auth.face(), Face::Initials("ZK".into()));
    }

    #[test]
    fn the_photo_may_be_announced_before_the_initials() {
        let mut auth = AuthFace::default();
        assert_eq!(auth.take(None, png(BLOB)), Next::Fetch(BLOB.into()));
        auth.photo_fetched(true);
        assert_eq!(auth.face(), Face::SignedOut, "nobody is signed in yet");
        assert_eq!(auth.take(initials(), PhotoSignal::Unchanged), Next::Nothing);
        assert_eq!(auth.face(), Face::Photo);
    }

    #[test]
    fn photo_signal_reads_only_a_blob_url_or_zero() {
        assert_eq!(photo_signal(""), PhotoSignal::Unchanged);
        assert_eq!(photo_signal("#menus&auth=MB"), PhotoSignal::Unchanged);
        assert_eq!(photo_signal("#auth=MB&ap=0"), PhotoSignal::NoPhoto);
        let encoded = "blob%3Ahttps%3A%2F%2Fexample.test%2F0a1b2c3d-0000-4000-8000-000000000001";
        assert_eq!(photo_signal(&format!("#menus&auth=MB&ap={encoded}")), png(BLOB));
        assert_eq!(photo_signal(&format!("#AP={BLOB}&l=hi")), png(BLOB));
        // The last one wins.
        assert_eq!(photo_signal(&format!("#ap=0&ap={encoded}")), png(BLOB));
        // Anything a link could point at is never fetched.
        for bad in [
            "#ap=https%3A%2F%2Fexample.test%2Fa.png",
            "#ap=%2Fmedia%2Fa.png",
            "#ap=data%3Aimage%2Fpng%3Bbase64%2CAAAA",
            "#ap=blob%3A",
            "#ap=blob%3Aa%20b",
            "#ap=",
            "#ap=1",
        ] {
            assert_eq!(photo_signal(bad), PhotoSignal::Unchanged, "{bad}");
        }
        let long = format!("#ap=blob:{}", "a".repeat(300));
        assert_eq!(photo_signal(&long), PhotoSignal::Unchanged);
    }

    #[test]
    fn hash_without_photo_keeps_every_other_segment() {
        assert_eq!(hash_without_photo(""), None);
        assert_eq!(hash_without_photo("#menus&auth=MB&l=hi"), None);
        assert_eq!(
            hash_without_photo(&format!("#menus&auth=MB&ap={BLOB}&l=hi")).as_deref(),
            Some("#menus&auth=MB&l=hi")
        );
        assert_eq!(hash_without_photo("#ap=0").as_deref(), Some(""));
        assert_eq!(hash_without_photo("#auth=MB&AP=0").as_deref(), Some("#auth=MB"));
        // What is put back carries no `ap=` (no second round).
        let cleaned = hash_without_photo(&format!("#auth=MB&ap={BLOB}&ap=0")).unwrap();
        assert_eq!(hash_without_photo(&cleaned), None);
        assert_eq!(photo_signal(&cleaned), PhotoSignal::Unchanged);
    }
}
