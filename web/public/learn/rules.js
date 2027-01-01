// 별빛 배달부의 규칙. 한 줄에 일곱 칸씩, 위에서부터 세 줄이에요.
// S 출발, D 닫힌 문, O 열린 문, B 발판, # 벽, . 빈칸
const exampleRoom = [
  "....#..",
  "S.#...D",
  "..B.#..",
];

function start(room) {
  return { x: 1, y: 2, open: room[1][6] === "O", won: false, frame: 0, left: false };
}

// 화살표 하나를 읽을 때마다 이 함수를 한 번 불러요.
function move(room, robot, arrow) {
  if (robot.won) return robot;

  let x = robot.x;
  let y = robot.y;
  if (arrow === "→") x = x + 1;
  if (arrow === "←") x = x - 1;
  if (arrow === "↓") y = y + 1;
  if (arrow === "↑") y = y - 1;

  // 다음 칸을 먼저 살펴봐요. 막혔다면 원래 자리에 있어요.
  if (x < 1 || x > 7 || y < 1 || y > 3) {
    return { ...robot, blocked: "방 밖으로 나갈 수 없어요." };
  }
  // 첫 칸의 번호는 1이고, 컴퓨터가 세는 첫 번호는 0이에요.
  const tile = room[y - 1][x - 1];
  if (tile === "#") return { ...robot, blocked: "벽이 막고 있어요." };
  if (tile === "D" && !robot.open) {
    return { ...robot, blocked: "문이 닫혀 있어요. 먼저 발판을 밟아 보세요." };
  }

  let open = robot.open;
  if (tile === "B") open = true;
  const won = tile === "D" || tile === "O";

  // 걸음을 옮길 때 그림을 바꿔요. 네 번째 다음에는 첫 그림으로 돌아와요.
  let frame = robot.frame + 1;
  if (frame === 4) frame = 0;
  let left = robot.left;
  if (arrow === "←") left = true;
  if (arrow === "→") left = false;
  return { x, y, open, won, frame, left };
}

// 친구가 만든 설계도도 같은 규칙으로 읽어요.
function readRoom(text) {
  const rows = text.trim().toUpperCase().split(/\r?\n/);
  if (rows.length !== 3 || rows.some(row => row.length !== 7)) {
    throw Error("한 줄에 일곱 칸씩 세 줄을 써 주세요.");
  }
  if (!/^[.#B]{7}S[.#B]{5}[DO][.#B]{7}$/.test(rows.join(""))) {
    throw Error("가운데 줄의 첫 칸은 S, 끝은 D 또는 O예요. 나머지는 . # B만 써요.");
  }
  if (rows.join("").split("B").length !== 2) {
    throw Error("발판 B를 딱 한 개 놓아 주세요.");
  }
  return rows;
}
