//! "What's new": what each release changed, written by hand for the people
//! who use Vale, one entry per version in both languages. Shown after an
//! update (`app_update`) and in Settings → Tentang. A test fails when the
//! version in `Cargo.toml` has no entry, so a release cannot skip it. A point
//! that names a Settings place gets a `go` target; the Settings test checks it resolves.

use crate::i18n::{Key, Lang};
use crate::ui::settings_layout::Section;
use crate::update::parse_version;

/// Where a point's "Buka" link leads in Settings: the page, whether it is the
/// sticky-note widget's page, and the row to open.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Go {
    pub section: Section,
    pub sticky: bool,
    pub row: Key,
}

/// One release: 1-5 short points in each language.
pub struct Entry {
    pub version: &'static str,
    pub id: &'static [&'static str],
    pub en: &'static [&'static str],
    /// Point index → Settings target, sorted by index.
    pub go: &'static [(usize, Go)],
}

/// Newest first. Add the entry for a version before bumping it.
pub static ENTRIES: &[Entry] = &[
    Entry {
        version: "5.13.0",
        id: &[
            "Dua gaya 3D untuk maskot: Bulu asli dan Lampu tidur. Pilih di Pengaturan → Maskot → Gaya.",
            "Berlaku untuk semua maskot, dan semua ceritanya ikut 3D.",
            "Gaya Datar tetap bawaan. Kalau tidak kamu ganti, maskotnya sama seperti sebelumnya.",
            "Gaya 3D butuh sekitar 20 MB memori tambahan, dan kartu grafis hanya saat maskot bergerak.",
        ],
        en: &[
            "Two 3D styles for the mascot: Real fur and Night light. Pick in Settings → Mascot → Style.",
            "They work for every mascot, and all the stories are in 3D too.",
            "Flat stays the default. If you change nothing, the mascot looks the same as before.",
            "3D takes about 20 MB more memory, and the graphics card only while the mascot moves.",
        ],
        go: &[(
            0,
            Go {
                section: Section::Cat,
                sticky: false,
                row: Key::MascotLookLabel,
            },
        )],
    },
    Entry {
        version: "5.12.0",
        id: &[
            "Tambah acara di Kalender tanpa login Google. Acaranya disimpan di PC ini.",
            "Acara di PC ini bisa kamu ubah, hapus, dan beri pengingat.",
            "Kalau Google tersambung, acara PC tampil di samping acara Google dengan ikon monitor.",
            "Saat menambah acara, pilih mau simpan di PC ini atau di Google.",
            "Acara di PC ini tidak pernah dikirim ke Google, dan tetap ada walau Google diputuskan.",
        ],
        en: &[
            "Add events to the Calendar without a Google login. They are saved on this PC.",
            "You can edit and delete events on this PC, and set a reminder for each.",
            "With Google connected, PC events show beside Google events with a monitor icon.",
            "When you add an event, choose whether to save it on this PC or in Google.",
            "Events on this PC are never sent to Google and stay when you disconnect Google.",
        ],
        go: &[],
    },
    Entry {
        version: "5.11.1",
        id: &[
            "Gambar video dari browser, seperti YouTube, kini tampil utuh di halaman Musik.",
            "Sisa ruang di sekitarnya diisi versi blur dari gambar yang sama.",
            "Gambar sampul yang kecil kini diperbesar lebih halus, jadi tidak terlalu buram.",
            "Gambar kecil di kartu lirik tidak lagi gepeng: sekarang dipotong di bagian tengah.",
        ],
        en: &[
            "A video picture from the browser, like YouTube, now shows whole on the Music page.",
            "The room around it is filled with a blurred copy of the same picture.",
            "Small covers are now enlarged more smoothly, so they look less blurry.",
            "The small picture on the lyrics card is no longer squashed: it is cropped to the centre.",
        ],
        go: &[],
    },
    Entry {
        version: "5.11.0",
        id: &[
            "Halaman Notes sekarang digulir dengan roda mouse atau touchpad, tanpa tombol \"+N lagi\".",
            "Catatannya banyak? Untuk pindah halaman, putar roda di judul atau di titik bawah.",
            "Tiga tampilan Notes: Kartu, Daftar dan Ringkas. Ganti lewat ikon di sebelah + Baru.",
            "Tampilan yang kamu pilih diingat, juga setelah Vale dibuka ulang.",
        ],
        en: &[
            "The Notes page now scrolls with the mouse wheel or a touchpad, with no \"+N more\" button.",
            "Many notes? To change pages, turn the wheel over the title or the dots at the bottom.",
            "Three Notes views: Cards, List and Compact. Switch with the icons beside + New.",
            "The view you pick is remembered, also after Vale restarts.",
        ],
        go: &[],
    },
    Entry {
        version: "5.10.1",
        id: &[
            "Setup Vale baru: pakai setelan Vale sekali klik, atau atur sendiri dalam 4 langkah.",
            "Coba langsung di notch kecil: maskot bereaksi, fitur muncul, dan cara buka bisa dicoba.",
            "Jalankan lagi kapan saja dari tray (Setup ulang…) atau Pengaturan → Umum.",
            "Klik kanan kartu hitung mundur yang sedang diedit tidak lagi membuang kartu barunya.",
        ],
        en: &[
            "A new Vale setup: take Vale's setup in one click, or set it up yourself in 4 steps.",
            "Try it on a small notch: the mascot reacts, features appear, and you try how it opens.",
            "Run it again any time from the tray (Run setup again…) or Settings → General.",
            "Right-clicking a countdown card while you edit it no longer throws the new card away.",
        ],
        go: &[(
            2,
            Go {
                section: Section::General,
                sticky: false,
                row: Key::SetupRow,
            },
        )],
    },
    Entry {
        version: "5.10.0",
        id: &[
            "Widget baru: Hitung mundur. Tekan (+) di Pengaturan → Widget untuk membuat kartunya.",
            "Kartu menghitung hari ke tanggal pilihanmu, dan notch memberi tahu saat harinya tiba.",
            "Kertas baru untuk catatan tempel dan kartu: Kaca, blur langsung dari layar di belakangnya.",
            "Kaca berasap di latar gelap, buram putih di latar terang, dan tetap masuk screenshot.",
        ],
        en: &[
            "A new widget: Countdown. Press (+) in Settings → Widgets to make a card.",
            "Cards count the days to a date you pick, and the notch tells you when it arrives.",
            "A new paper for sticky notes and cards: Glass, a live blur of the screen behind it.",
            "Glass turns smoky on a dark background, frosted on a light one, and stays in screenshots.",
        ],
        go: &[],
    },
    Entry {
        version: "5.9.1",
        id: &[
            "Klik kanan kartu Clipboard untuk melihat gambar atau teksnya secara utuh di panel.",
            "Klik gambar di pratinjau untuk ukuran aslinya, lalu gerakkan mouse untuk menggeser.",
            "Gambar yang kamu salin mulai versi ini tetap tajam setelah Vale dibuka ulang.",
            "Gambar aslinya disimpan terenkripsi di PC ini (maks. 20 MB), terhapus bersama kartunya.",
        ],
        en: &[
            "Right-click a Clipboard card to see its whole picture or text in the panel.",
            "Click the picture in the preview for its real size, then move the mouse to pan.",
            "Pictures you copy from this version on stay sharp after Vale restarts.",
            "Their originals are kept encrypted on this PC (up to 20 MB) and go with the card.",
        ],
        go: &[(
            3,
            Go {
                section: Section::Clipboard,
                sticky: false,
                row: Key::ClipPersist,
            },
        )],
    },
    Entry {
        version: "5.9.0",
        id: &[
            "Pengaturan kini punya kotak cari (Ctrl+F): ketik, lalu klik untuk langsung ke sana.",
            "Ambil teks (Ctrl+Shift+C) di screenshot: teks di gambar langsung disalin, offline.",
            "Poin di Apa yang baru kini punya tautan Buka ke pengaturannya.",
            "Isi Tembus kini juga membuat panel dan notifikasi tembus pandang.",
            "Garis putih di atas tombol Kaca hilang, dan maskot di Tembus tak lagi berbayang.",
        ],
        en: &[
            "Settings now has a search box (Ctrl+F): type, then click to jump straight there.",
            "Get text (Ctrl+Shift+C) on a screenshot copies the text in the picture, offline.",
            "Points in What's new now have an Open link to their setting.",
            "The See-through fill now makes the panel and notices see-through too.",
            "Glass buttons lost their white top line; the mascot on See-through has no dark box.",
        ],
        go: &[(
            3,
            Go {
                section: Section::Appearance,
                sticky: false,
                row: Key::NotchFill,
            },
        )],
    },
    Entry {
        version: "5.8.0",
        id: &[
            "Isi notch baru: Kaca. Pilih di Pengaturan → Tampilan → Notch.",
            "Kaca menampilkan layar di belakangnya secara langsung, buram seperti kaca asli.",
            "Di atas latar gelap kacanya berasap, di atas latar terang jadi buram putih.",
            "Selama Kaca aktif, notch tidak ikut masuk screenshot atau rekaman layar.",
        ],
        en: &[
            "A new notch fill: Glass. Pick it in Settings → Appearance → Notch.",
            "Glass shows the screen behind it live, blurred like real glass.",
            "Over a dark background it turns smoky, over a light one it turns frosted.",
            "While Glass is on, the notch stays out of screenshots and screen recordings.",
        ],
        go: &[(
            0,
            Go {
                section: Section::Appearance,
                sticky: false,
                row: Key::NotchFill,
            },
        )],
    },
    Entry {
        version: "5.7.0",
        id: &[
            "Maskot keempat: Corgi. Pilih di Pengaturan → Maskot.",
            "Bulu corgi: Jeruk, Karamel, Merle biru atau Krem. Telinganya berkibas saat senang.",
            "Corgi punya tiga cerita sendiri di sekitar notch.",
            "Aksesori baru untuk semua maskot: Bandana.",
        ],
        en: &[
            "A fourth mascot: the Corgi. Pick it in Settings → Mascot.",
            "Corgi coats: Orange, Caramel, Blue merle or Cream. Its ears flap when it's happy.",
            "The Corgi has three stories of its own around the notch.",
            "A new accessory for every mascot: the Bandana.",
        ],
        go: &[
            (
                0,
                Go {
                    section: Section::Cat,
                    sticky: false,
                    row: Key::MascotLabel,
                },
            ),
            (
                1,
                Go {
                    section: Section::Cat,
                    sticky: false,
                    row: Key::CatColorLabel,
                },
            ),
            (
                3,
                Go {
                    section: Section::Cat,
                    sticky: false,
                    row: Key::CatAccessoryLabel,
                },
            ),
        ],
    },
    Entry {
        version: "5.6.4",
        id: &[
            "Jam 01.00 sampai 04.00 maskot menguap dan mengajakmu tidur (Pengaturan → Maskot).",
            "Maskot di catatan tempel kini sesuai pilihanmu: kucing, falk, atau gurita.",
            "Pengaturan catatan tempel punya halaman sendiri: Widget → Catatan tempel → Atur.",
            "Instalasi baru: screenshot langsung digambari di layar, tanpa membuka editor.",
        ],
        en: &[
            "From 1 to 4 a.m. the mascot yawns and tells you to sleep (Settings → Mascot).",
            "The mascot on sticky notes now matches yours: cat, cockatiel or octopus.",
            "Sticky note settings have their own page: Widgets → Sticky notes → Settings.",
            "New installs: you draw on a screenshot right on screen, without the editor.",
        ],
        go: &[
            (
                0,
                Go {
                    section: Section::Cat,
                    sticky: false,
                    row: Key::SleepReminder,
                },
            ),
            (
                2,
                Go {
                    section: Section::Widgets,
                    sticky: true,
                    row: Key::StickyName,
                },
            ),
            (
                3,
                Go {
                    section: Section::Clipboard,
                    sticky: false,
                    row: Key::ShotAfterCaptureSetting,
                },
            ),
        ],
    },
    Entry {
        version: "5.6.3",
        id: &[
            "Folder di shelf kini muncul di link HP dan laptop, diunduh sebagai satu file zip.",
            "Sticky note bisa diubah ukurannya dari semua sisi dan pojok.",
            "Sticky note yang digulung bisa diubah lebarnya dari sisi kiri atau kanan.",
        ],
        en: &[
            "Folders on the shelf now show up on the phone and laptop link, as one zip file.",
            "Sticky notes can be resized from every side and corner.",
            "A rolled-up sticky note can change its width from its left or right side.",
        ],
        go: &[],
    },
    Entry {
        version: "5.6.2",
        id: &[
            "Tanda tangan ketik: pilih satu dari empat gaya tulisan tangan.",
            "Tanda tangan dan paraf yang sudah ditempel bisa diganti hitam, biru, atau merah.",
            "Tombol Ulangi di tab Gambar kini menghapus coretan, tidak membuat titik.",
            "Notch kembali ke paling atas bila tertutup jendela aplikasi lain.",
        ],
        en: &[
            "Typed signature: pick one of four handwriting styles.",
            "A placed signature or initials can switch to black, blue or red.",
            "Start over in the Draw tab now clears the drawing instead of adding a dot.",
            "The notch comes back on top when another app's window covers it.",
        ],
        go: &[],
    },
    Entry {
        version: "5.6.1",
        id: &[
            "Falk Abu-abu kini Kuning: kuning seluruhnya, tanpa pita abu-abu di bawah pipi.",
            "Pilihanmu tetap tersimpan: falk Abu-abu otomatis menjadi Kuning.",
        ],
        en: &[
            "Falk's Grey coat is now Yellow: yellow all over, no grey band under the cheeks.",
            "Your pick is kept: a Grey falk becomes Yellow on its own.",
        ],
        go: &[],
    },
    Entry {
        version: "5.6.0",
        id: &[
            "Tanda tangani dokumen: klik kanan kartu shelf → Tanda tangani (PDF, gambar, Office).",
            "Tambahkan tanda tangan, paraf, tanggal, teks atau centang. Hasilnya file baru.",
            "Teks bisa diberi font, tebal, miring, garis bawah dan warna (Ctrl+B, I, U).",
            "Screenshot bisa diputar di editor: tombol putar atau Ctrl+R.",
            "Mode Langsung di layar kini memutar potongan di tempat, tanpa membuka editor.",
        ],
        en: &[
            "Sign documents: right-click a shelf card → Sign (PDF, images, Office files).",
            "Add a signature, initials, date, text or check. You get a new file next to it.",
            "Text can take a font, bold, italic, underline and colour (Ctrl+B, I, U).",
            "Screenshots can turn in the editor: the rotate buttons or Ctrl+R.",
            "On screen mode now turns the picked region in place, without opening the editor.",
        ],
        go: &[],
    },
    Entry {
        version: "5.5.7",
        id: &[
            "Transkrip tidak lagi berisi tanda seru saja: hasil GPU yang rusak diulang di CPU.",
            "Notch Jadi muka: mata maskot tidak lagi gepeng saat Claude bekerja.",
            "Notifikasi Claude kini kecil di samping lirik, tidak lagi menutupi barisnya.",
            "Lirik yang terlambat (contoh: Heaven, Bryan Adams) kini pas, diambil ulang sekali.",
            "Lirik di notch Jadi muka dengan Headphone tidak lagi terpotong.",
        ],
        en: &[
            "Transcripts no longer come out as only exclamation marks: a broken GPU run retries on CPU.",
            "Notch Face: the mascot's eyes are no longer flat while Claude works.",
            "A Claude notice is now small beside the lyric, so it no longer covers the line.",
            "Late lyrics (for example Heaven by Bryan Adams) are now in time, fetched once more.",
            "Lyrics on the Face notch with the Headphone are no longer cut off.",
        ],
        go: &[],
    },
    Entry {
        version: "5.5.6",
        id: &[
            "Maskot bisa bermain tiap jam bulat: Pengaturan → Maskot → Tiap jam.",
            "Tombol info di Pengaturan → Maskot menjelaskan tiap pilihan animasi otomatis.",
        ],
        en: &[
            "The mascot can play on the hour: Settings → Mascot → On the hour.",
            "The info button in Settings → Mascot explains each automatic animation choice.",
        ],
        go: &[],
    },
    Entry {
        version: "5.5.5",
        id: &[
            "Notch kini punya warna sendiri: Pengaturan → Tampilan → Warna notch.",
            "Polos tetap gelap seperti bezel. Gradasi memudar ke warna maskot.",
            "Jadi muka mengubah notch jadi wajah maskot, lengkap dengan aksesorinya.",
        ],
        en: &[
            "The notch can have its own colour: Settings → Appearance → Notch colour.",
            "Plain stays dark like the bezel. Gradient fades into your mascot's colour.",
            "Face turns the notch into your mascot's face, accessories included.",
        ],
        go: &[],
    },
    Entry {
        version: "5.5.2",
        id: &[
            "Shelf: salin link HP dari tampilan QR, lalu buka di browser laptop lain.",
            "Di halaman itu, file bisa langsung ditarik dan dilepas untuk dikirim.",
            "Laptop yang tersambung kini disebut Laptop, bukan HP.",
        ],
        en: &[
            "Shelf: copy the phone link from the QR view and open it in another laptop's browser.",
            "On that page you can drag and drop files to send them.",
            "A connected laptop is now called Laptop, not phone.",
        ],
        go: &[],
    },
    Entry {
        version: "5.5.1",
        id: &[
            "Cerita maskot tidak berhenti lagi saat mouse digeser, hanya saat notch diklik.",
            "Mengecil jadi mata kini memakai wajah maskot pilihanmu: kucing, falk, atau gurita.",
        ],
        en: &[
            "Mascot stories no longer stop when the mouse moves, only when you click the notch.",
            "Shrink to eyes now shows the face of the mascot you picked: cat, cockatiel or octopus.",
        ],
        go: &[],
    },
    Entry {
        version: "5.5.0",
        id: &[
            "Maskot kini memainkan cerita pendek di sekitar notch: sepuluh cerita untuk tiga maskot.",
            "Klik kanan notch → Mainkan maskot. Seberapa sering: Pengaturan → Maskot.",
            "Shelf: kartu gambar punya gambar kecil, klik kanan → Pratinjau gambar.",
            "Clipboard: tombol Hapus semua mengosongkan riwayat, item yang di-pin tetap ada.",
            "Klik kanan di notch tidak lagi menutup panel yang sedang terbuka.",
        ],
        en: &[
            "The mascot now plays short stories around the notch: ten stories for three mascots.",
            "Right-click the notch → Play the mascot. How often: Settings → Mascot.",
            "Shelf: image cards show a small picture; right-click → Preview image.",
            "Clipboard: a Clear all button empties the history; pinned items stay.",
            "A right-click on the notch no longer closes the open panel.",
        ],
        go: &[],
    },
    Entry {
        version: "5.3.1",
        id: &[
            "Pindah ke PC lain: ekspor dan impor pengaturan di Pengaturan → Tentang.",
            "Link HP bisa lewat Tailscale: pilih Wi-Fi atau Tailscale di tampilan QR.",
        ],
        en: &[
            "Move to another PC: export and import your settings in Settings → About.",
            "The phone link can run over Tailscale: pick Wi-Fi or Tailscale on the QR view.",
        ],
        go: &[],
    },
];

pub fn points(entry: &Entry, lang: Lang) -> &'static [&'static str] {
    match lang {
        Lang::Id => entry.id,
        Lang::En => entry.en,
    }
}

/// The entries newer than `seen` up to `current`, newest first. When `seen`
/// is not a version (empty, or edited by hand) only `current`'s own entry.
pub fn since(seen: &str, current: &str) -> Vec<&'static Entry> {
    since_in(ENTRIES, seen, current)
}

fn since_in<'a>(entries: &'a [Entry], seen: &str, current: &str) -> Vec<&'a Entry> {
    let Some(current) = parse_version(current) else {
        return Vec::new();
    };
    match parse_version(seen) {
        Some(seen) => entries
            .iter()
            .filter(|e| matches!(parse_version(e.version), Some(v) if v > seen && v <= current))
            .collect(),
        None => entries
            .iter()
            .filter(|e| parse_version(e.version) == Some(current))
            .collect(),
    }
}

/// The newest `n` entries (the Settings card).
pub fn latest(n: usize) -> &'static [Entry] {
    &ENTRIES[..n.min(ENTRIES.len())]
}

/// What a start does about What's new.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartAction {
    /// Nothing: the version was already seen.
    None,
    /// Remember the running version in memory, show nothing (a fresh install
    /// or a downgrade). The next save writes it.
    Store,
    /// Remember it, write it now and show the notice.
    Show,
}

impl StartAction {
    /// Whether the start writes `config.json` itself. Only a shown notice
    /// must not repeat; a write for the others would move a hand-edited file
    /// that failed to parse aside at launch.
    pub fn saves_now(self) -> bool {
        self == StartAction::Show
    }
}

/// `fresh`: the first run, before onboarding ended. A `seen` that is not a
/// version on an existing install is an upgrade from a release without this
/// feature.
pub fn start_action(seen: &str, current: &str, fresh: bool) -> StartAction {
    let Some(now) = parse_version(current) else {
        return StartAction::None;
    };
    match parse_version(seen) {
        Some(was) if was == now => StartAction::None,
        Some(was) if was > now => StartAction::Store,
        Some(_) => StartAction::Show,
        Option::None if seen.is_empty() && fresh => StartAction::Store,
        Option::None => StartAction::Show,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn entry(version: &'static str) -> Entry {
        Entry {
            version,
            id: &["x"],
            en: &["x"],
            go: &[],
        }
    }

    static FIXTURE: [Entry; 4] = [entry("5.3.4"), entry("5.3.3"), entry("5.3.2"), entry("5.3.1")];
    static GAP: [Entry; 2] = [entry("5.3.4"), entry("5.3.2")];

    fn versions(found: Vec<&Entry>) -> Vec<&str> {
        found.into_iter().map(|e| e.version).collect()
    }

    #[test]
    fn table_has_an_entry_for_the_running_version() {
        assert!(
            ENTRIES.iter().any(|e| e.version == env!("CARGO_PKG_VERSION")),
            "write the What's new entry in src/whats_new.rs before bumping the version"
        );
    }

    #[test]
    fn table_is_well_formed() {
        let mut last = None;
        for e in ENTRIES {
            let v = crate::update::parse_version(e.version)
                .unwrap_or_else(|| panic!("{} does not parse", e.version));
            if let Some(last) = last {
                assert!(v < last, "{} is not older than the entry before it", e.version);
            }
            last = Some(v);
            for points in [e.id, e.en] {
                assert!((1..=5).contains(&points.len()), "{}: 1-5 points", e.version);
                for p in points {
                    assert!(!p.trim().is_empty(), "{}: empty point", e.version);
                    assert!(p.chars().count() <= 90, "{}: point too long: {p}", e.version);
                }
            }
        }
    }

    #[test]
    fn since_lists_the_range_newest_first() {
        assert_eq!(
            versions(since_in(&FIXTURE, "5.3.1", "5.3.4")),
            ["5.3.4", "5.3.3", "5.3.2"]
        );
        assert!(since_in(&FIXTURE, "5.3.4", "5.3.4").is_empty());
        assert_eq!(versions(since_in(&GAP, "5.3.1", "5.3.4")), ["5.3.4", "5.3.2"]);
        assert!(since_in(&GAP, "5.3.4", "5.4.0").is_empty());
    }

    #[test]
    fn since_with_unknown_seen_gives_only_the_current_entry() {
        for seen in ["", "abc", "5.3"] {
            assert_eq!(versions(since_in(&FIXTURE, seen, "5.3.3")), ["5.3.3"], "{seen:?}");
            assert!(since_in(&GAP, seen, "5.3.3").is_empty(), "{seen:?}");
        }
    }

    #[test]
    fn since_ahead_of_current_is_empty() {
        assert!(since_in(&FIXTURE, "6.0.0", "5.3.4").is_empty());
    }

    #[test]
    fn start_action_rules() {
        use StartAction::{None, Show, Store};
        let cases = [
            ("5.3.1", "5.3.1", false, None),
            // A fresh install that quit before onboarding ended: stays silent.
            ("5.3.1", "5.3.1", true, None),
            ("", "5.3.1", true, Store),
            ("", "5.3.1", false, Show),
            ("abc", "5.3.1", false, Show),
            ("5.3.0", "5.3.1", false, Show),
            ("5.3.0", "5.3.1", true, Show),
            ("6.0.0", "5.3.1", false, Store),
            ("5.3.0", "not-a-version", false, None),
        ];
        for (seen, current, fresh, want) in cases {
            assert_eq!(start_action(seen, current, fresh), want, "{seen:?} {current:?} {fresh}");
        }
    }

    #[test]
    fn only_show_writes_the_config_at_start() {
        // A write at start would move a hand-edited config.json that failed
        // to parse aside; a fresh install or a downgrade waits for the next save.
        assert!(StartAction::Show.saves_now());
        assert!(!StartAction::Store.saves_now());
        assert!(!StartAction::None.saves_now());
    }

    #[test]
    fn latest_clamps() {
        assert!(latest(0).is_empty());
        assert_eq!(latest(99).len(), ENTRIES.len());
    }

    #[test]
    fn go_points_inside_the_entry() {
        for e in ENTRIES {
            let mut last = None;
            for (i, _) in e.go {
                assert!(*i < e.id.len() && *i < e.en.len(), "{} point {i}", e.version);
                assert!(last < Some(*i), "{} go not sorted/unique", e.version);
                last = Some(*i);
            }
        }
        let v = |s: &str| ENTRIES.iter().find(|e| e.version == s).unwrap().go.iter().map(|g| g.0).collect::<Vec<_>>();
        assert_eq!(v("5.8.0"), [0]);
        assert_eq!(v("5.7.0"), [0, 1, 3]);
        assert_eq!(v("5.6.4"), [0, 2, 3]);
    }
}
