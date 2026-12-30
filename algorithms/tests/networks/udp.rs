use algorithms::networks::udp::{
    Cargo, Lane, Message, Race, Stream, race, random_losses, share_in_time,
};

const MS: u64 = 1000;

/// 50 messages in a second, as for a voice.
const VOICE: Stream = Stream {
    interval: 20 * MS,
    delay: 60 * MS,
    jitter: 0,
    service: 0,
    loss: 0.0,
};

fn losing(count: usize, lost: &[usize]) -> Vec<bool> {
    (0..count).map(|i| lost.contains(&i)).collect()
}

fn delays(race: &Race, end: impl Fn(&Message) -> Option<u64>) -> Vec<Option<u64>> {
    let messages = race.messages.iter();
    messages.map(|m| end(m).map(|time| time - m.made)).collect()
}

#[test]
fn a_lost_message_holds_back_all_that_arrive_before_its_second_copy() {
    let race = race(&VOICE, &losing(40, &[20]), 1);
    // Hello, welcome, and then the first message.
    assert_eq!(race.messages[0].udp, Some(60 * MS));
    assert_eq!(race.messages[0].in_order, Some(180 * MS));
    // The third message after it makes the third equal answer. Then the copy leaves.
    let back = race.messages[20].made + (3 * 20 + 3 * 60) * MS;
    assert_eq!(race.messages[20].udp, None);
    assert_eq!(race.messages[20].in_order, Some(back));
    for (number, message) in race.messages.iter().enumerate().skip(21) {
        let arrived = message.made + 60 * MS;
        assert_eq!(message.udp, Some(arrived));
        assert_eq!(message.arrived, Some(arrived), "{number}");
        assert_eq!(message.in_order, Some(arrived.max(back)), "{number}");
    }
    // Those made in the 180 ms before the last moment to be on time.
    let held = race.messages.iter().filter(|m| m.in_order > m.arrived);
    assert_eq!(held.count(), 8);
}

#[test]
fn only_the_clock_saves_the_last_message() {
    let race = race(&VOICE, &losing(30, &[29]), 1);
    let again: Vec<_> = race.trips.iter().filter(|t| t.again).collect();
    assert_eq!(again.len(), 1);
    // Nothing comes after it, so there are no equal answers. The clock started with the last
    // answer that brought news, and it runs for two round trips.
    let last_news = race.messages[28].made + 2 * 60 * MS;
    assert_eq!(again[0].start, last_news + 2 * 2 * 60 * MS);
}

#[test]
fn both_lanes_lose_the_same_first_copies_and_only_one_repeats_them() {
    let stream = Stream {
        jitter: 40 * MS,
        loss: 0.2,
        ..VOICE
    };
    let lost = random_losses(400, 0.2, 3);
    let race = race(&stream, &lost, 9);
    let first = |lane| {
        let own = race.trips.iter().filter(|t| t.lane == lane);
        let mut list: Vec<_> = own
            .filter(|t| t.cargo == Cargo::Message && !t.again)
            .map(|t| (t.number, t.lost, t.end - t.start))
            .collect();
        list.sort_unstable();
        list
    };
    assert_eq!(first(Lane::Udp), first(Lane::Tcp));
    assert!(race.trips.iter().all(|t| t.lane == Lane::Tcp || !t.again));
    // Everything arrives in order in one lane, and exactly the rest in the other.
    let times: Vec<_> = race.messages.iter().map(|m| m.in_order.unwrap()).collect();
    assert!(times.is_sorted());
    let missing = race.messages.iter().filter(|m| m.udp.is_none()).count();
    assert_eq!(missing, lost.iter().filter(|&&lost| lost).count());
    // The delays vary by two intervals, so some messages overtake others. Two neighbors swap with
    // a chance of 1/8, which is the area where one delay is over 20 ms longer than the other.
    let swaps = race.out_of_order();
    assert!((20..80).contains(&swaps), "{swaps}");
}

#[test]
fn datagrams_win_with_little_time_and_the_ordered_lane_with_much() {
    let stream = Stream { loss: 0.1, ..VOICE };
    let lost = random_losses(5000, 0.1, 5);
    let race = race(&stream, &lost, 1);
    let (udp, tcp) = (delays(&race, |m| m.udp), delays(&race, |m| m.in_order));
    let arrived = lost.iter().filter(|&&lost| !lost).count() as f64 / 5000.0;
    assert_eq!(share_in_time(udp.iter().copied(), 60 * MS), arrived);
    assert_eq!(share_in_time(udp, 60_000 * MS), arrived);
    assert!(share_in_time(tcp.iter().copied(), 60 * MS) < 0.7);
    assert_eq!(share_in_time(tcp, 60_000 * MS), 1.0);
    assert_eq!(share_in_time([], 5), 0.0);
}
