// file://에서도 바로 열 수 있도록 같은 폴더의 일반 스크립트만 사용합니다.
"use strict";
const byId = id => document.getElementById(id);
const text = (id, message, tone = "") => {
  const element = byId(id);
  element.textContent = message;
  element.dataset.tone = tone;
};
const arrows = { "←": "왼쪽", "↑": "위", "↓": "아래", "→": "오른쪽" };
const keyboard = { ArrowLeft: "←", ArrowUp: "↑", ArrowDown: "↓", ArrowRight: "→" };

for (const scene of document.querySelectorAll(".sky")) {
  scene.insertAdjacentHTML("afterbegin", night());
}

// 1. 한 장씩 바꾸고 마지막 그림 뒤에 다시 첫 그림을 보여 줍니다.
let pose = 0, flipped = false, filmTimer;
const poses = byId("poses");
for (let n = 0; n < 4; n++) {
  const button = document.createElement("button");
  button.onclick = () => { stopFilm(); showPose(n); };
  poses.append(button);
}

function showPose(n) {
  pose = n % 4;
  byId("walker").innerHTML = courier(pose, flipped);
  for (const [i, button] of Array.from(poses.children).entries()) {
    if (button.dataset.left !== String(flipped)) {
      button.innerHTML = courier(i, flipped) + (i + 1);
      button.dataset.left = flipped;
    }
    button.setAttribute("aria-pressed", i === pose);
  }
  const direction = flipped ? "왼쪽" : "오른쪽";
  const descriptions = ["주황색 발이 앞", "청록색 발을 들어요", "청록색 발이 앞", "주황색 발을 들어요"];
  text("pose", `그림 ${pose + 1} / 4 · ${direction} 보기 · ${descriptions[pose]}`);
}

function stopFilm() {
  clearInterval(filmTimer);
  filmTimer = undefined;
  text("animate", "이어 보기");
}

byId("next-frame").onclick = () => { stopFilm(); showPose(pose + 1); };
byId("animate").onclick = () => {
  if (filmTimer) return stopFilm();
  text("animate", "멈추기");
  filmTimer = setInterval(() => showPose(pose + 1), 260);
};
byId("mirror").onclick = () => {
  flipped = !flipped;
  byId("mirror").setAttribute("aria-pressed", flipped);
  showPose(pose);
};
showPose(0);

// 2번 교실과 4번 교실은 같은 규칙과 그림을 씁니다.
const tileNames = { ".": "빈칸", "#": "벽", S: "출발", B: "발판", D: "닫힌 문", O: "열린 문" };
function board(id, room, robot, editing = false) {
  const element = byId(id + "-board");
  const door = robot.open ? "O" : "D";
  byId(id + "-info").innerHTML = ["#", "B", door].map(tile =>
    "<span>" + tileArt(tile, robot.open) + tileNames[tile] + "</span>").join("");
  const descriptions = [];
  room.forEach((row, y) => [...row].forEach((tile, x) => {
    const here = robot.x === x + 1 && robot.y === y + 1;
    const name = tileNames[tile === "D" ? door : tile];
    const label = `${x + 1}칸 ${y + 1}줄 ${name}${here ? ", 로봇" : ""}`;
    if (tile !== "." || here) descriptions.push(label);
    const index = y * 7 + x;
    let cell = element.children[index];
    if (!cell || (cell.tagName === "BUTTON") !== editing) {
      const replacement = document.createElement(editing ? "button" : "div");
      replacement.className = "cell";
      if (editing) replacement.onclick = () => editTile(x, y);
      if (cell) cell.replaceWith(replacement);
      else element.append(replacement);
      cell = replacement;
    }
    if (editing) cell.setAttribute("aria-label", label);
    cell.innerHTML = tileArt(tile, robot.open) + (here ? courier(robot.frame, robot.left) : "");
  }));
  if (!editing) element.setAttribute("aria-label", descriptions.join(". "));
  else element.setAttribute("aria-label", "방 설계도");
}

function describe(robot) {
  if (robot.won) return "배달 성공! 별이 문에 도착했어요.";
  if (robot.blocked) return robot.blocked;
  return `${robot.x}칸 ${robot.y}줄 · 문이 ${robot.open ? "열려" : "닫혀"} 있어요.`;
}

function directionButtons(id, onPress) {
  for (const [arrow, label] of Object.entries(arrows)) {
    const button = document.createElement("button");
    button.textContent = arrow;
    button.setAttribute("aria-label", label);
    button.onclick = () => onPress(arrow);
    byId(id).append(button);
  }
}

// 화살표를 고칠 때는 항상 같은 출발점에서 다시 검사합니다.
const commands = [];
let cursor = 0, runner = start(exampleRoom), runTimer;
function pauseRun() {
  clearInterval(runTimer);
  runTimer = undefined;
}

function showPath() {
  const program = byId("program");
  program.replaceChildren();
  if (!commands.length) program.textContent = "여기에 화살표가 모여요.";
  commands.forEach((arrow, i) => {
    const mark = document.createElement("span");
    mark.textContent = arrow;
    mark.className = i === cursor - 1 ? "current" : i < cursor ? "done" : "";
    program.append(mark);
  });
  for (const id of ["undo", "clear", "step", "run"]) byId(id).disabled = !commands.length;
  text("run", runTimer ? "멈추기" : "실행");
  let message = cursor ? `${cursor}번째 · ${describe(runner)}` : "화살표를 넣고 실행을 눌러요.";
  if (cursor && cursor === commands.length && !runner.blocked && !runner.won) message += " 명령을 더 넣어 봐요.";
  text("path-status", message, runner.won ? "success" : runner.blocked ? "hint" : "");
  board("path", exampleRoom, runner);
}

function rewind() {
  pauseRun();
  cursor = 0;
  runner = start(exampleRoom);
}
function appendCommand(arrow) {
  if (commands.length >= 32) {
    pauseRun();
    showPath();
    text("path-status", "화살표는 32개까지 넣을 수 있어요. 끝 지우기를 눌러 보세요.", "hint");
    return;
  }
  rewind();
  commands.push(arrow);
  showPath();
}
function finished() {
  return cursor >= commands.length || runner.won || runner.blocked;
}
function advance() {
  runner = move(exampleRoom, runner, commands[cursor]);
  cursor++;
  if (finished()) pauseRun();
  showPath();
}
directionButtons("commands", appendCommand);
byId("undo").onclick = () => { rewind(); commands.pop(); showPath(); };
byId("clear").onclick = () => { rewind(); commands.length = 0; showPath(); };
byId("step").onclick = () => {
  pauseRun();
  if (finished()) rewind();
  advance();
};
byId("run").onclick = () => {
  if (runTimer) { pauseRun(); showPath(); return; }
  if (finished()) rewind();
  runTimer = setInterval(advance, 480);
  advance();
};
showPath();

// 3. 고정된 그림과 움직이는 그림을 따로 숨겨 원인을 찾습니다.
let painted, hidden, steps;
function showBug() {
  const actor = byId("actor");
  byId("paint").innerHTML = painted ? courier() : "";
  actor.innerHTML = hidden ? "" : courier(steps % 4);
  actor.style.left = (37 + (steps % 5) * 8) + "%";
  byId("walk").disabled = hidden;
  byId("fix").disabled = !painted;
  text("hide-actor", hidden ? "움직이는 로봇 보이기" : "움직이는 로봇 숨기기");
  const message = painted
    ? hidden ? "왼쪽 로봇이 남았어요. 어느 그림을 고쳐야 할까요?" : "왼쪽과 오른쪽에 로봇이 한 대씩 있어요."
    : hidden ? "이제 방이 비었어요. 움직이는 로봇을 다시 보여 주세요." : "성공! 로봇이 한 대만 보여요. 한 걸음 더 걸어 보세요.";
  byId("scene").setAttribute("aria-label", message + " 걸음 수 " + steps);
  text("diagnosis", (steps ? steps + "걸음 · " : "") + message, !painted && !hidden ? "success" : "");
}
byId("walk").onclick = () => { steps++; showBug(); };
byId("hide-actor").onclick = () => { hidden = !hidden; showBug(); };
byId("fix").onclick = () => { painted = false; showBug(); };
byId("retry").onclick = () => { painted = true; hidden = false; steps = 0; showBug(); };
byId("retry").click();

// 4. 설계도 세 줄이 방의 원본입니다. 시험할 때는 로봇의 상태만 바꿉니다.
let room = [...exampleRoom], playing = false, tool = "#", player;
function showMaker(message) {
  if (!playing) player = start(room);
  board("make", room, player, !playing);
  byId("tools").hidden = playing;
  byId("play-arrows").hidden = !playing;
  byId("restart").hidden = !playing;
  byId("restore").hidden = playing;
  byId("open").checked = room[1][6] === "O";
  text("test", playing ? "방 고치기" : "게임 시작");
  text("make-status", message || (playing ? describe(player) : "도구를 고르고 바꿀 칸을 눌러요."),
    player.won ? "success" : player.blocked ? "hint" : "");
}
function updateRoom(rows, message) {
  room = rows;
  playing = false;
  byId("plan").value = room.join("\n");
  text("plan-status", "");
  showMaker(message);
}
function editTile(x, y) {
  const tile = room[y][x];
  if ("SDO".includes(tile)) return showMaker("출발과 문은 고정돼 있어요.");
  if (tile === "B" && tool !== "B") return showMaker("발판 옮기기로 발판을 먼저 옮겨 주세요.");
  const rows = room.map(row => tool === "B" ? row.replace("B", ".") : row);
  rows[y] = rows[y].slice(0, x) + tool + rows[y].slice(x + 1);
  updateRoom(rows, `${x + 1}칸 ${y + 1}줄을 ${tileNames[tool]}으로 바꿨어요.`);
}
const tools = document.querySelectorAll("[data-tool]");
for (const button of tools) {
  button.onclick = () => {
    tool = button.dataset.tool;
    for (const other of tools) other.setAttribute("aria-pressed", other === button);
    showMaker(button.textContent + " · 바꿀 칸을 눌러요.");
  };
}
byId("open").onchange = event => {
  const rows = [...room];
  rows[1] = rows[1].slice(0, 6) + (event.target.checked ? "O" : "D");
  updateRoom(rows);
};
function begin() {
  playing = true;
  player = start(room);
  showMaker("방향키로 한 칸씩 움직여요.");
}
byId("test").onclick = () => {
  if (!playing) return begin();
  playing = false;
  showMaker();
};
byId("restart").onclick = begin;
byId("restore").onclick = () => updateRoom([...exampleRoom], "처음의 방을 불러왔어요.");
function play(arrow) {
  if (!playing || player.won) return;
  player = move(room, player, arrow);
  showMaker();
}
directionButtons("play-arrows", play);
byId("apply").onclick = () => {
  try {
    updateRoom(readRoom(byId("plan").value));
    text("plan-status", "설계도를 적용했어요. 게임을 시작해 보세요.");
  } catch (error) {
    text("plan-status", error.message);
  }
};
byId("copy").onclick = async () => {
  const input = byId("plan");
  try {
    await navigator.clipboard.writeText(input.value);
    text("plan-status", "복사했어요. 메모장에 붙여 넣어 보세요.");
  } catch {
    input.focus();
    input.select();
    text("plan-status", "세 줄을 선택했어요. 기기의 복사 기능을 사용하세요.");
  }
};
updateRoom(room);

function changeLesson() {
  const lesson = ["path", "bug", "make"].includes(location.hash.slice(1)) ? location.hash.slice(1) : "frames";
  stopFilm();
  pauseRun();
  showPath();
  for (const item of document.querySelectorAll("nav a")) {
    if (item.hash === "#" + lesson) item.setAttribute("aria-current", "step");
    else item.removeAttribute("aria-current");
  }
  for (const section of document.querySelectorAll("main section")) section.hidden = section.id !== lesson;
  byId(lesson).querySelector("h1").focus({ preventScroll: true });
  window.scrollTo(0, 0);
}
window.addEventListener("hashchange", changeLesson);
window.addEventListener("keydown", event => {
  const arrow = keyboard[event.key];
  if (!arrow || event.target.matches("input, textarea") || event.altKey || event.ctrlKey || event.metaKey) return;
  const action = !byId("path").hidden ? appendCommand : !byId("make").hidden && playing ? play : null;
  if (!action) return;
  event.preventDefault();
  if (!event.repeat) action(arrow);
});
changeLesson();
