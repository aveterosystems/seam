// SPDX-License-Identifier: AGPL-3.0-only
use super::*;

#[test]
fn a_bubble_keeps_the_pictures_shape_within_240_wide() {
    assert_eq!(bubble_size(4000, 3000), (240, 180));
    assert_eq!(bubble_size(3000, 4000), (225, 300));
    assert_eq!(bubble_size(1000, 1000), (240, 240));
    // Small ones aren't enlarged
    assert_eq!(bubble_size(160, 120), (160, 120));
    // A panorama's sliver is still something to click; a tiny one is drawn at the least size
    assert_eq!(bubble_size(6000, 500), (240, 72));
    assert_eq!(bubble_size(10, 10), (72, 72));
    // No size said: 4:3
    assert_eq!(bubble_size(0, 0), (240, 180));
    assert_eq!(fit(0, 0, 400, 300, 0), (400, 300));
}

#[test]
fn scaling_keeps_the_shape_and_never_enlarges() {
    assert_eq!(scaled(4000, 3000, 1600), (1600, 1200));
    assert_eq!(scaled(3000, 4000, 1600), (1200, 1600));
    assert_eq!(scaled(800, 600, 1600), (800, 600));
    assert_eq!(scaled(10_000, 1, 1600), (1600, 1));
    assert_eq!(scaled(0, 0, 1600), (1, 1));
}

#[test]
fn a_picture_says_who_sent_it() {
    assert_eq!(label(false, "Sam", 0, 1), "Picture from Sam");
    assert_eq!(label(true, "", 0, 1), "Picture you sent");
    assert_eq!(label(false, " ", 0, 1), "Picture");
    assert_eq!(label(false, "Sam", 1, 3), "Picture 2 of 3 from Sam");
}

/// A fake encoder: bytes in proportion to the pixels and the quality, recording each try.
fn fake(
    per_pixel_at_100: f64,
    tries: &mut Vec<(u32, u32, u8)>,
) -> impl FnMut(u32, u32, u8) -> Option<Vec<u8>> + '_ {
    move |w, h, q| {
        tries.push((w, h, q));
        let n = (w as f64 * h as f64 * per_pixel_at_100 * q as f64 / 100.0) as usize;
        Some(vec![0; n])
    }
}

#[test]
fn a_picture_that_fits_goes_at_the_largest_side_and_best_quality() {
    let mut tries = Vec::new();
    let p = shrink(4000, 3000, fake(0.1, &mut tries)).unwrap();
    assert_eq!((p.width, p.height), (1600, 1200));
    assert!(!p.too_big);
    assert_eq!(tries, [(1600, 1200, 85)]);
}

#[test]
fn quality_comes_down_before_the_size_does() {
    let mut tries = Vec::new();
    // 1600×1200 at 85 is 326 KB; at 72, 276 KB
    let p = shrink(4000, 3000, fake(0.2, &mut tries)).unwrap();
    assert_eq!(tries, [(1600, 1200, 85), (1600, 1200, 72)]);
    assert_eq!(p.data.len(), 276_480);
    assert!(p.data.len() <= MAX_SEND_BYTES);
}

#[test]
fn then_the_size_comes_down_until_it_fits() {
    let mut tries = Vec::new();
    let p = shrink(4000, 3000, fake(0.6, &mut tries)).unwrap();
    assert!(p.data.len() <= MAX_SEND_BYTES);
    assert!(!p.too_big);
    // Every quality at 1600, then 1280 from the best quality again
    assert_eq!(
        &tries[..5],
        &[
            (1600, 1200, 85),
            (1600, 1200, 72),
            (1600, 1200, 60),
            (1600, 1200, 48),
            (1280, 960, 85)
        ]
    );
    assert!(p.width < 1600);
}

#[test]
fn what_never_fits_goes_as_the_smallest_try_marked_too_big() {
    let mut tries = Vec::new();
    let p = shrink(4000, 3000, fake(50.0, &mut tries)).unwrap();
    assert!(p.too_big);
    assert_eq!((p.width, p.height), (640, 480));
    assert_eq!(
        p.data.len(),
        tries
            .iter()
            .map(|&(w, h, q)| (w as f64 * h as f64 * 50.0 * q as f64 / 100.0) as usize)
            .min()
            .unwrap()
    );
    assert_eq!(tries.len(), 20);
}

#[test]
fn a_small_picture_isnt_tried_at_every_side() {
    let mut tries = Vec::new();
    let p = shrink(300, 200, fake(50.0, &mut tries)).unwrap();
    assert!(p.too_big);
    assert_eq!(tries.len(), 4);
    assert!(tries.iter().all(|&(w, h, _)| (w, h) == (300, 200)));
}

#[test]
fn a_picture_that_cant_be_encoded_isnt_sent() {
    assert!(shrink(100, 100, |_, _, _| None).is_none());
}

#[test]
fn a_try_that_cant_be_encoded_is_passed_over_for_the_next() {
    // Too big at 85, then 72 fails: 60 still goes
    let mut tries = Vec::new();
    let mut inner = fake(0.2, &mut tries);
    let p = shrink(
        4000,
        3000,
        |w, h, q| {
            if q == 72 { None } else { inner(w, h, q) }
        },
    )
    .unwrap();
    assert!(!p.too_big);
    assert_eq!((p.width, p.height), (1600, 1200));
    assert!(p.data.len() <= MAX_SEND_BYTES);

    // Nothing fits and some tries fail: the smallest that didn't fail goes, marked too big
    let p = shrink(4000, 3000, |w, h, _q| {
        if w == 640 {
            None
        } else {
            Some(vec![0; (w * h) as usize])
        }
    })
    .unwrap();
    assert!(p.too_big);
    assert_eq!((p.width, p.height), (800, 600));
}

#[test]
fn a_paste_or_choice_lands_only_in_the_draft_it_was_made_in() {
    let d = Draft::default();
    let pasted = d.now();
    assert!(d.is(pasted), "nothing happened meanwhile: it lands");
    // Another conversation opened while the clipboard was read: the composer was cleared
    d.next();
    assert!(!d.is(pasted));
    // A picture being made ready is stale once another replaces it
    let first = d.next();
    let second = d.next();
    assert!(!d.is(first) && d.is(second));
}

#[test]
fn send_needs_words_or_a_ready_picture() {
    let ready = Attached::Ready(Prepared {
        data: vec![1],
        width: 1,
        height: 1,
        too_big: false,
    });
    assert!(!can_send("", &Attached::None, false));
    assert!(!can_send("  \n", &Attached::None, false));
    assert!(can_send("hi", &Attached::None, false));
    assert!(can_send("", &ready, false));
    assert!(can_send("hi", &ready, false));
    // Still being made ready: it would go without it
    assert!(!can_send("hi", &Attached::Preparing, false));
    // Paused: nothing goes
    assert!(!can_send("hi", &ready, true));
    assert_eq!(
        send_tooltip("", &Attached::Preparing, false),
        "Getting the picture ready"
    );
    assert_eq!(send_tooltip("", &ready, false), "Send");
    assert_eq!(
        send_tooltip("", &Attached::None, false),
        "Write a text to send"
    );
    assert_eq!(send_tooltip("hi", &ready, true), "Paused on your phone");
}

#[test]
fn the_chip_says_what_will_go() {
    assert_eq!(chip_words(&Attached::None), None);
    assert_eq!(
        chip_words(&Attached::Preparing),
        Some(("Picture", Some("Getting it ready".into())))
    );
    let ready = Attached::Ready(Prepared {
        data: vec![0; 241_500],
        width: 1600,
        height: 1200,
        too_big: false,
    });
    assert_eq!(chip_words(&ready), Some(("Picture", Some("242 KB".into()))));
}

#[test]
fn a_picture_not_in_the_view_yet_is_on_its_way() {
    assert_eq!(full(None), Full::Loading);
    assert_eq!(full(Some(PictureState::Loading)), Full::Loading);
    assert_eq!(full(Some(PictureState::Ready)), Full::Ready);
    assert_eq!(full(Some(PictureState::Failed)), Full::Failed);
}

#[test]
fn a_saved_picture_is_named_by_its_kind() {
    assert_eq!(file_name("image/jpeg"), "Picture.jpg");
    assert_eq!(file_name("image/png"), "Picture.png");
    assert_eq!(file_name("application/octet-stream"), "Picture.jpg");
}

#[test]
fn a_prepared_picture_never_prints_its_bytes() {
    let p = Prepared {
        data: vec![0xAB; 3],
        width: 1,
        height: 1,
        too_big: false,
    };
    assert_eq!(
        format!("{p:?}"),
        "Prepared { bytes: 3, too_big: false, .. }"
    );
}

fn bubble(id: &str, pictures: &[&str]) -> super::super::Item {
    super::super::Item::Bubble(Box::new(super::super::BubbleLook {
        id: id.into(),
        text: String::new(),
        attachment: None,
        attachment_hint: None,
        pictures: pictures
            .iter()
            .map(|p| PictureLook {
                id: (*p).into(),
                message_id: id.into(),
                width: 4,
                height: 3,
                preview: Vec::new(),
                from_here: false,
                label: "Picture".into(),
            })
            .collect(),
        outgoing: false,
        sender: None,
        sender_name: None,
        last_in_run: true,
        time: "10:42".into(),
        status: None,
        unsent: None,
    }))
}

#[test]
fn only_the_pictures_still_in_a_conversation_keep_their_drawings() {
    let items = vec![
        super::super::Item::Time("Today".into()),
        bubble("m1", &["p1", "p2"]),
        bubble("m2", &[]),
        bubble("m3", &["p3"]),
    ];
    let shown = shown_ids(&items);
    assert_eq!(shown, ["p1", "p2", "p3"].into_iter().collect());
    assert!(
        !shown.contains("gone"),
        "a picture taken out lets its drawing go"
    );
}

#[test]
fn a_picture_with_no_words_beside_it_says_its_time() {
    assert_eq!(picture_tooltip(true, "10:42"), "Open Full Size\n10:42");
    assert_eq!(picture_tooltip(false, "10:42"), "Open Full Size");
    assert_eq!(picture_tooltip(true, ""), "Open Full Size");
}

#[test]
fn the_viewer_keeps_a_picture_it_drew_and_offers_try_again_only_where_it_can_help() {
    let never = || -> Drawn { panic!("not drawn again") };
    // Drawn once: still shown when a later ask pushes it out of the core's memory
    for state in [Full::Loading, Full::Failed, Full::Ready] {
        assert_eq!(viewer_page(state, true, never), ViewerPage::Picture);
    }
    assert_eq!(
        viewer_page(Full::Loading, false, never),
        ViewerPage::Loading
    );
    assert_eq!(viewer_page(Full::Failed, false, never), ViewerPage::Failed);
    assert_eq!(
        viewer_page(Full::Ready, false, || Drawn::Yes),
        ViewerPage::Picture
    );
    // Gone before it was drawn: asking again brings it back
    assert_eq!(
        viewer_page(Full::Ready, false, || Drawn::NoBytes),
        ViewerPage::Failed
    );
    // Its bytes don't draw: asking again would hand over the same ones
    assert_eq!(
        viewer_page(Full::Ready, false, || Drawn::CantDraw),
        ViewerPage::Undrawable
    );
}
