//! The faces and signs of the emoji picker, with the words they are found by.

pub struct Emoji {
    pub ch: &'static str,
    pub name: &'static str,
    pub words: &'static str,
}

macro_rules! emojis {
    ($($ch:expr, $name:expr, $words:expr);+ $(;)?) => {
        pub const EMOJIS: &[Emoji] = &[$(Emoji { ch: $ch, name: $name, words: $words }),+];
    };
}

emojis! {
    "😀","grinning face","happy smile glad"; "😁","beaming face","happy smile"; "😂","face with tears of joy","laugh cry haha";
    "🤣","rolling on the floor laughing","laugh lol rofl"; "😊","smiling face with smiling eyes","blush happy warm";
    "😍","smiling face with heart-eyes","love adore crush"; "🥰","smiling face with hearts","love adore";
    "😘","face blowing a kiss","kiss love"; "😎","smiling face with sunglasses","cool shades"; "🤩","star-struck","wow star eyes";
    "🥳","partying face","celebrate party birthday"; "😌","relieved face","calm content"; "😴","sleepy face","tired sleep";
    "🤔","thinking face","hmm wonder question"; "🤨","face with raised eyebrow","suspicious doubt"; "😐","neutral face","meh blank";
    "😑","expressionless face","unimpressed"; "🙄","face with rolling eyes","annoyed whatever"; "😬","grimacing face","awkward oops";
    "😔","pensive face","sad sorry thoughtful"; "😞","disappointed face","sad let down";
    "😢","crying face","sad tear cry"; "😭","loudly crying face","sob cry sad"; "😱","face screaming in fear","shock scared scream";
    "😡","enraged face","angry mad rage"; "😤","face with steam from nose","angry triumph huff"; "🥺","pleading face","please puppy sad";
    "😳","flushed face","embarrassed blush hot"; "🥵","hot face","heat sweat"; "🥶","cold face","freezing ice";
    "🤯","exploding head","mind blown shock"; "🤮","face vomiting","sick ill"; "🤧","sneezing face","sneeze sick";
    "😷","face with medical mask","mask sick doctor"; "🤒","face with thermometer","fever sick ill"; "🤕","face with head-bandage","hurt sick";
    "🤠","cowboy hat face","cowboy yeehaw"; "🥸","disguised face","incognito glasses fake";
    "👍","thumbs up","yes good ok like approve"; "👎","thumbs down","no bad dislike"; "👌","OK hand","ok perfect";
    "✌️","victory hand","peace win"; "🤞","crossed fingers","luck hope"; "🤟","love-you gesture","rock love";
    "👏","clapping hands","applause clap bravo"; "🙌","raising hands","celebrate hooray praise"; "🙏","folded hands","pray please thanks";
    "🤝","handshake","deal agreement meet"; "💪","flexed biceps","strong muscle power"; "🖖","vulcan salute","live long prosper";
    "👋","waving hand","hello hi bye"; "🤚","raised back of hand","stop hand"; "🖐️","hand with fingers splayed","hand";
    "✋","raised hand","stop wait"; "👊","oncoming fist","punch bro"; "✊","raised fist","power protest";
    "❤️","red heart","love heart"; "🧡","orange heart","love"; "💛","yellow heart","love happy";
    "💚","green heart","love nature"; "💙","blue heart","love trust"; "💜","purple heart","love";
    "🖤","black heart","dark love"; "🤍","white heart","pure love"; "💔","broken heart","sad heartbreak breakup";
    "💯","hundred points","100 perfect score"; "🔥","fire","hot lit flame"; "⭐","star","favorite star";
    "🌟","glowing star","sparkle star shine"; "✨","sparkles","shine magic new"; "💥","collision","boom bang explode";
    "💫","dizzy","stars woozy"; "🎉","party popper","celebrate party tada"; "🎊","confetti ball","celebrate party";
    "🎈","balloon","party birthday"; "🎁","wrapped gift","present birthday surprise"; "🏆","trophy","win winner champion cup";
    "🥇","first place medal","gold win first"; "⚽","soccer ball","football sport"; "🏀","basketball","sport hoop";
    "🎮","video game","game controller play"; "🎲","game die","dice random game"; "♟️","chess pawn","chess game";
    "☕","hot beverage","coffee tea cup drink"; "🍺","beer mug","beer drink cheers"; "🍷","wine glass","wine drink";
    "🍕","pizza","food slice"; "🍔","hamburger","burger food"; "🍟","french fries","fries food";
    "🍣","sushi","food japanese fish"; "🍰","shortcake","cake dessert sweet birthday"; "🍩","doughnut","donut sweet";
    "🍎","red apple","apple fruit"; "🍌","banana","fruit"; "🍓","strawberry","fruit berry sweet";
    "🐶","dog face","puppy dog pet"; "🐱","cat face","kitty cat pet"; "🐭","mouse face","mouse pet";
    "🐰","rabbit face","bunny rabbit"; "🦊","fox","fox animal"; "🐻","bear","bear animal";
    "🐼","panda","panda bear animal"; "🐨","koala","koala animal"; "🐯","tiger face","tiger cat animal";
    "🦁","lion","lion king animal"; "🐸","frog","frog animal"; "🐵","monkey face","monkey animal";
    "🙈","see-no-evil monkey","monkey shy see no evil"; "🙉","hear-no-evil monkey","monkey hear no evil";
    "🙊","speak-no-evil monkey","monkey speak no evil"; "👻","ghost","boo spooky halloween";
    "💀","skull","death dead scary"; "👾","alien monster","game space invader"; "🤖","robot","bot robot machine";
    "🎃","jack-o-lantern","halloween pumpkin"; "🎄","christmas tree","christmas holiday tree";
    "☀️","sun","sunny weather day"; "🌙","crescent moon","night moon sleep"; "🌠","shooting star","night sky wish";
    "☁️","cloud","weather cloud sky"; "🌧️","cloud with rain","rain weather"; "❄️","snowflake","snow winter cold";
    "⚡","high voltage","lightning zap power electric"; "🌈","rainbow","rainbow weather color";
    "🌍","globe showing Europe-Africa","earth world globe"; "🌎","globe showing Americas","earth world";
    "🚀","rocket","space launch rocket ship"; "✈️","airplane","plane travel flight"; "🚗","automobile","car drive vehicle";
    "🏠","house","home house"; "🏢","office building","office work building"; "🏫","school","school building";
    "💡","light bulb","idea lightbulb think"; "📱","mobile phone","phone mobile smartphone"; "💻","laptop","computer laptop";
    "⌚","watch","time watch clock"; "📚","books","books read library study"; "✏️","pencil","pencil write draw";
    "✂️","scissors","cut scissors"; "🔒","locked","lock secure private"; "🔑","key","key password unlock";
    "💰","money bag","money rich bag cash"; "💸","money with wings","spend money flying";
    "📌","pushpin","pin note"; "📎","paperclip","paperclip attach"; "✉️","envelope","mail letter envelope";
    "✅","check mark button","check yes done ok"; "❌","cross mark","no wrong cross"; "⭕","red circle","o exact";
    "❓","question mark","question what"; "❗","exclamation mark","alert important bang"; "💢","anger symbol","angry mad";
    "💤","zzz","sleep zzz snore"; "💬","speech balloon","talk chat bubble say"; "👀","eyes","look see eyes watch";
    "👃","nose","nose smell"; "👂","ear","ear hear listen"; "👅","tongue","tongue taste lick";
    "🦄","unicorn","unicorn magic horse"; "🐢","turtle","turtle slow animal"; "🐙","octopus","octopus sea animal";
    "🦋","butterfly","butterfly insect pretty"; "🌸","cherry blossom","flower spring pink sakura";
    "🌹","rose","rose flower love"; "🌻","sunflower","flower sunflower yellow"; "🌲","evergreen tree","tree forest pine";
    "🍀","four leaf clover","luck clover green"; "🎵","musical note","music note song"; "🎶","musical notes","music notes song";
    "🎧","headphone","music headphones listen"; "🎤","microphone","mic sing microphone karaoke";
    "⚠️","warning","warning caution alert"; "♻️","recycling symbol","recycle green cycle"
}

/// The emojis matching a search, best first. Empty words give the whole list in its own order.
pub fn search(q: &str) -> Vec<&'static Emoji> {
    let q = q.trim().to_lowercase();
    if q.is_empty() {
        return EMOJIS.iter().collect();
    }
    let terms: Vec<&str> = q.split_whitespace().collect();
    let mut scored: Vec<(i32, usize, &Emoji)> = EMOJIS
        .iter()
        .enumerate()
        .filter_map(|(i, e)| {
            let name = e.name.to_lowercase();
            let words = e.words;
            let mut score = 0;
            for t in &terms {
                if name.starts_with(t) {
                    score += 3;
                } else if name.contains(t) {
                    score += 2;
                } else if words.contains(t) {
                    score += 1;
                } else {
                    return None;
                }
            }
            Some((score, i, e))
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    scored.into_iter().map(|(_, _, e)| e).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn found_by_name_and_word() {
        assert_eq!(search("")[0].ch, "😀");
        assert!(search("heart").iter().any(|e| e.ch == "❤️"));
        assert!(search("cat").iter().any(|e| e.ch == "🐱"));
        assert!(search("smiling").len() > 2);
        assert!(search("zzzz").is_empty());
        assert!(search("red heart").iter().any(|e| e.ch == "❤️"));
    }
}
