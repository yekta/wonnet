//! The words of a thread row, who wrote, as "Alice, me (3)", and of a thread's and its
//! messages' headers.

use std::collections::HashSet;

use chrono::TimeZone;
use mail_protocol::{Address, Recipients, invisible};

use crate::api::{DetailRow, Named};
use crate::render::dates;

/// The thread's senders in the order they first wrote, "me" for the user's own addresses, first
/// names when there are several, with the number of messages when there is more than one.
pub fn senders(from: &[Address], me: &HashSet<String>) -> String {
    let mut people: Vec<&Address> = Vec::new();
    for address in from {
        if !people.iter().any(|known| known.email == address.email) {
            people.push(address);
        }
    }
    let name = |address: &Address, short: bool| -> String {
        if me.contains(&address.email) {
            return "me".into();
        }
        let full = address.display();
        match short {
            true => full.split_whitespace().next().unwrap_or(full).to_string(),
            false => full.to_string(),
        }
    };
    let short = people.len() > 1;
    let names: Vec<String> = match people.len() {
        0 => vec!["(no sender)".into()],
        1..=3 => people.iter().map(|address| name(address, short)).collect(),
        count => vec![name(people[0], true), "…".into(), name(people[count - 2], true), name(people[count - 1], true)],
    };
    let mut text = names.join(", ").replace(", …,", " …");
    if from.len() > 1 {
        text.push_str(&format!(" ({})", from.len()));
    }
    text
}

/// The line under a thread's subject, as who wrote and who they wrote to. Mail one person sent
/// is "Roger Cotes to me@example.com"; a conversation, where several wrote, is everyone in it,
/// "Roger, Ann & me@example.com". The user's own addresses are written out, last, so it shows
/// which of their accounts the mail is in.
pub fn participants(from: &[Address], to: &[Address], me: &HashSet<String>) -> Vec<Named> {
    let distinct = |addresses: &[&Address]| -> Vec<Address> {
        let mut seen = HashSet::new();
        addresses
            .iter()
            .filter(|address| seen.insert(address.email.clone()))
            .map(|address| (*address).clone())
            .collect()
    };
    let names = |people: &[Address]| -> Vec<Named> {
        let short = people.len() > 1;
        people
            .iter()
            .map(|address| {
                let full = address.display();
                let label = match (me.contains(&address.email), short) {
                    (true, _) => address.email.clone(),
                    (false, true) => full.split_whitespace().next().unwrap_or(full).to_string(),
                    (false, false) => full.to_string(),
                };
                Named { label, email: address.email.clone(), then: ",".into() }
            })
            .collect()
    };
    let writers = distinct(&from.iter().collect::<Vec<_>>());
    if writers.len() > 1 {
        let (mine, others): (Vec<&Address>, Vec<&Address>) =
            from.iter().chain(to).partition(|address| me.contains(&address.email));
        let mut everyone = names(&distinct(&[others, mine].concat()));
        then_last(&mut everyone, "");
        let count = everyone.len();
        everyone[count - 2].then = " &".into();
        return everyone;
    }
    let recipients: Vec<&Address> =
        to.iter().filter(|address| !writers.iter().any(|writer| writer.email == address.email)).collect();
    let mut line = names(&writers);
    let mut recipients = names(&distinct(&recipients));
    then_last(&mut line, if recipients.is_empty() { "" } else { " to" });
    then_last(&mut recipients, "");
    line.extend(recipients);
    line
}

fn then_last(line: &mut [Named], then: &str) {
    let Some(last) = line.last_mut() else { return };
    last.then = then.into();
}

/// The names in a line, with commas between them.
fn listed<'a>(addresses: impl IntoIterator<Item = &'a Address>, label: impl Fn(&Address) -> String) -> Vec<Named> {
    let mut line: Vec<Named> = addresses
        .into_iter()
        .map(|address| Named { label: label(address), email: address.email.clone(), then: ",".into() })
        .collect();
    then_last(&mut line, "");
    line
}

/// How someone is written in a message's lines: their name, else their whole address.
fn name_or_address(address: &Address) -> String {
    address.name.clone().unwrap_or_else(|| address.email.clone())
}

/// The line under a message's sender, "to Ann Lee, cy@x.com", the user's own addresses written
/// out so it shows which account it came to.
pub fn recipients_line(people: &Recipients, me: &HashSet<String>) -> String {
    let names: Vec<String> = people
        .to
        .iter()
        .chain(&people.cc)
        .chain(&people.bcc)
        .map(|address| if me.contains(&address.email) { address.email.clone() } else { name_or_address(address) })
        .collect();
    match names.is_empty() {
        true => "to undisclosed recipients".into(),
        false => format!("to {}", names.join(", ")),
    }
}

/// Who a message is from and to, with their whole addresses, and when it was sent, as Gmail's
/// "show details" lists them.
pub fn details<Tz: TimeZone>(from: &Address, people: &Recipients, date: i64, zone: &Tz) -> Vec<DetailRow>
where
    Tz::Offset: std::fmt::Display,
{
    let reply_to = match people.reply_to.iter().all(|address| address.email == from.email) {
        true => &[][..],
        false => &people.reply_to[..],
    };
    let mut rows =
        vec![DetailRow { label: "from".into(), people: listed([from], name_or_address), text: String::new() }];
    for (label, addresses) in [("reply to", reply_to), ("to", &people.to), ("cc", &people.cc), ("bcc", &people.bcc)] {
        if addresses.is_empty() {
            continue;
        }
        rows.push(DetailRow { label: label.into(), people: listed(addresses, name_or_address), text: String::new() });
    }
    rows.push(DetailRow { label: "date".into(), people: Vec::new(), text: dates::full(date, zone) });
    rows
}

/// A snippet without the invisible words newsletters pad their preview with (`&#847;&zwnj;`
/// and the like), which macOS stretches a line's spaces over.
pub fn snippet(text: &str) -> String {
    text.split_whitespace().filter(|word| !word.chars().all(invisible)).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(name: &str, email: &str) -> Address {
        Address::new(Some(name), email)
    }

    fn me() -> HashSet<String> {
        HashSet::from(["me@example.com".to_string()])
    }

    #[test]
    fn one_sender_keeps_the_full_name() {
        assert_eq!(senders(&[person("Alice Smith", "a@x.com")], &me()), "Alice Smith");
        assert_eq!(
            senders(&[person("Alice Smith", "a@x.com"), person("Alice Smith", "a@x.com")], &me()),
            "Alice Smith (2)"
        );
    }

    #[test]
    fn several_senders_use_first_names_and_me() {
        let thread =
            [person("Alice Smith", "a@x.com"), Address::new(None, "me@example.com"), person("Alice Smith", "a@x.com")];
        assert_eq!(senders(&thread, &me()), "Alice, me (3)");
    }

    #[test]
    fn many_senders_keep_the_first_and_the_last_two() {
        let thread = [
            person("Ann Lee", "a@x.com"),
            person("Bob Ray", "b@x.com"),
            person("Cy Twombly", "c@x.com"),
            person("Di Fox", "d@x.com"),
            person("Ed Wood", "e@x.com"),
        ];
        assert_eq!(senders(&thread, &me()), "Ann … Di, Ed (5)");
    }

    fn line(names: &[Named]) -> String {
        names.iter().map(|named| format!("{}{}", named.label, named.then)).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn mail_one_person_sent_is_from_them_to_its_recipients() {
        let roger = person("Roger Cotes", "r@x.com");
        let me_address = Address::new(None, "me@example.com");
        let names = participants(std::slice::from_ref(&roger), &[me_address.clone(), me_address.clone()], &me());
        assert_eq!(line(&names), "Roger Cotes to me@example.com");
        assert_eq!(names[0].email, "r@x.com");
        assert_eq!(line(&participants(&[person("Ann Lee", "a@x.com")], &[], &me())), "Ann Lee");
    }

    #[test]
    fn a_conversation_is_everyone_in_it_with_me_last() {
        let roger = person("Roger Cotes", "r@x.com");
        let me_address = Address::new(None, "me@example.com");
        assert_eq!(
            line(&participants(&[me_address, roger.clone()], &[roger, person("Ann Lee", "a@x.com")], &me())),
            "Roger, Ann & me@example.com"
        );
    }

    #[test]
    fn a_message_is_to_names_or_whole_addresses() {
        let recipients = Recipients {
            to: vec![Address::new(None, "copyright@patreon.com"), Address::new(Some("Me"), "me@example.com")],
            cc: vec![person("Bo Ray", "bo@x.com")],
            ..Recipients::default()
        };
        assert_eq!(recipients_line(&recipients, &me()), "to copyright@patreon.com, me@example.com, Bo Ray");
        assert_eq!(recipients_line(&Recipients::default(), &me()), "to undisclosed recipients");
    }

    #[test]
    fn details_list_whole_addresses_and_the_full_date() {
        let recipients = Recipients {
            to: vec![Address::new(None, "copyright@patreon.com"), person("Bo Ray", "bo@x.com")],
            reply_to: vec![person("Ann Lee", "ann@x.com")],
            ..Recipients::default()
        };
        let date = chrono::DateTime::parse_from_rfc3339("2026-11-28T17:57:00Z").unwrap().timestamp_millis();
        let rows = details(&person("Ann Lee", "ann@x.com"), &recipients, date, &chrono::Utc);
        let shown: Vec<(String, String)> = rows
            .iter()
            .map(|row| {
                let people = row.people.iter().map(|named| format!("{} <{}>{}", named.label, named.email, named.then));
                (
                    row.label.clone(),
                    if row.people.is_empty() { row.text.clone() } else { people.collect::<Vec<_>>().join(" ") },
                )
            })
            .collect();
        let expected = [
            ("from", "Ann Lee <ann@x.com>"),
            ("to", "copyright@patreon.com <copyright@patreon.com>, Bo Ray <bo@x.com>"),
            ("date", "Sat, Nov 28, 2026 at 5:57 PM"),
        ];
        assert_eq!(shown, expected.map(|(label, text)| (label.to_string(), text.to_string())));
    }

    #[test]
    fn snippets_drop_invisible_padding() {
        let padded = "Log in to view card details \u{034F}\u{200C} \u{034F}\u{200C} \u{00AD} \u{FEFF}";
        assert_eq!(snippet(padded), "Log in to view card details");
        assert_eq!(
            snippet("A family 👨\u{200D}👩\u{200D}👧 and می\u{200C}خواهم"),
            "A family 👨\u{200D}👩\u{200D}👧 and می\u{200C}خواهم"
        );
    }
}
