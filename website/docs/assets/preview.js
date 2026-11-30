const choices = document.querySelector(".erosion-choices");
const screen = document.getElementById("erosion-screen");
const exhibit = document.getElementById("erosion-exhibit");
function showExhibit() {
  const option = exhibit.selectedOptions[0];
  screen.src = option.value;
  screen.alt = option.dataset.alt;
}
exhibit.addEventListener("change", showExhibit);
choices.addEventListener("click", event => {
  const selected = event.target.closest("button");
  if (!selected) return;
  for (const button of choices.querySelectorAll("button")) {
    button.setAttribute("aria-pressed", String(button === selected));
  }
  const isGallery = selected === choices.querySelector("button");
  exhibit.parentElement.hidden = !isGallery;
  if (isGallery) {
    showExhibit();
  } else {
    screen.src = selected.dataset.image;
    screen.alt = selected.dataset.alt;
  }
});

const demo = document.getElementById("chart-demo");
const playback = document.getElementById("chart-playback");
const poster = demo.src;
const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)");
function playChart(playing) {
  demo.src = playing ? demo.dataset.animation : poster;
  playback.textContent = playing ? "Stop animation" : "Play animation";
}
playback.hidden = false;
playChart(!reducedMotion.matches);
playback.addEventListener("click", () => playChart(demo.src === poster));
reducedMotion.addEventListener("change", () => playChart(!reducedMotion.matches));
