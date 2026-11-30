// Field clients encode a pair of words and one decimal digit in the last six
// base-32 characters. Word order is part of the invite format.
const {randomInt} = require("node:crypto");
const words = require("./short-words.json");
const alphabet = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
function newCode(compact) {
  if (!compact) return Array.from({length:8}, () => alphabet[randomInt(32)]).join("");
  let n = randomInt(words.length ** 2 * 10);
  let suffix = "";
  for (let i = 0; i < 6; i++) {
    suffix = alphabet[n % 32] + suffix;
    n = Math.floor(n / 32);
  }
  return "FC" + suffix;
}
module.exports = {newCode};
