// The documents of the RAG page, and questions whose answers are known. The hut does not exist: no
// language model can know its rules, so the answers can only come from here.

export const HUT = `# Opening times
Falcon Hut is open from the first Saturday in June to the last Sunday in October. In winter, one small room with four beds stays unlocked for emergencies. Breakfast is from six to eight. The kitchen closes at nine in the evening, and the lights go out at ten. On Mondays the warden walks down to the valley to buy food, so nobody answers the phone before four in the afternoon.

# Beds and prices
A bed in the large dormitory costs 28 euros, and a bed in one of the three small rooms costs 41 euros. Children under twelve pay half. Members of the mountain club get eight euros off. Bring your own sleeping bag, because there are only wool blankets. Please pay in cash: the card reader needs a network, and there is none up here. Cancel two days before, or you pay ten euros for the empty bed.

# Water and power
The water comes from a spring behind the hut. In a dry August the spring gives little water, and then the shower stays closed. Boil the water before you drink it. The power comes from solar panels on the roof and a battery in the cellar. If the lights go out during the day, first check the red switch next to the cellar door. If that does not help, turn off the refrigerator and wait for the sun.

# The way up
The path starts at the chapel in Oberried and takes about three hours. After heavy rain, do not take the path through the gorge, because stones fall there. Use the forest road instead, which takes an hour longer. The last bus from Oberried leaves at 18:40, and on Sundays at 17:10. Dogs are welcome, but keep them on a leash near the cows.

# If someone is hurt
Call 112. The only place with a signal is the bench above the landing place of the helicopter. The first aid box hangs in the hallway, to the left of the stairs. Write down the time and what happened. For a snake bite, keep the leg still and do not cut the wound. The nearest doctor has her practice next to the bakery in Oberried.
`;

/** Questions to click on. */
export const QUESTIONS = [
  "When does the last bus leave?",
  "Can we bring our dog?",
  "How do children pay?",
  "What if the lights go out?",
  "Is there wifi?",
  "Who won the football match?",
];

/** A question, and words from the sentence that answers it. */
export const KNOWN = [
  ["When does the last bus leave?", "The last bus from Oberried"],
  ["Can we bring our dog?", "Dogs are welcome"],
  ["How do children pay?", "Children under twelve pay half"],
  ["What if the lights go out during the day?", "red switch next to the cellar door"],
  ["Where can I find a doctor?", "The nearest doctor"],
  ["How long is the walk from the chapel?", "takes about three hours"],
  ["What time is breakfast?", "Breakfast is from six to eight"],
  ["Is the water good for drinking?", "Boil the water"],
  ["What does a single room cost?", "small rooms costs 41 euros"],
  ["What do I do after a snakebite?", "keep the leg still"],
  ["Which way is safe when it rains?", "do not take the path through the gorge"],
  ["Where does the electricity come from?", "The power comes from solar panels"],
];
