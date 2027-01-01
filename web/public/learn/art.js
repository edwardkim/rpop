// 수업용으로 그린 로봇과 밤하늘. 모든 그림을 작은 사각형으로 만들어요.
function svg(size, content, name = "") {
  return '<svg aria-hidden="true" class="' + name + '" viewBox="0 0 ' + size +
    '" shape-rendering="crispEdges">' + content + '</svg>';
}

function box(x, y, w, h, color) {
  return `<rect x="${x}" y="${y}" width="${w}" height="${h}" fill="${color}"/>`;
}

function courier(frame = 0, left = false) {
  const ink = "#121d3d", white = "#fff6df", teal = "#53daca", orange = "#ff8843";
  const bob = [0, 1, 0, 1][frame];
  function boot(x, y, color) {
    return box(x, y, 5, 5, ink) + box(x, y + 2, 7, 4, ink) +
      box(x + 1, y + 1, 3, 3, color) + box(x + 1, y + 3, 5, 2, color);
  }
  const far = boot([6, 10, 16, 12][frame], [17, 15, 17, 17][frame], teal);
  const near = boot([16, 12, 6, 10][frame], [17, 17, 17, 15][frame], orange);
  const body =
    // 별 모양 배달 가방과 몸통
    box(2, 10, 10, 9, ink) + box(3, 11, 8, 7, "#ec833a") +
    box(5, 12, 1, 5, "#ffdf6a") + box(3, 14, 5, 1, "#ffdf6a") +
    box(8, 11, 10, 8, ink) + box(9, 12, 8, 6, teal) +
    box(11, 13, 5, 4, ink) + box(12, 14, 3, 2, white) +
    // 안테나와 헬멧
    box(10, 1, 2, 4, ink) + box(9, 0, 4, 3, ink) + box(10, 0, 2, 2, "#ffcd55") +
    box(6, 3, 14, 10, ink) + box(5, 5, 16, 6, ink) + box(7, 4, 12, 8, white) +
    box(6, 6, 14, 4, white) + box(10, 6, 10, 5, ink) +
    box(12, 7, 2, 3, teal) + box(17, 7, 2, 3, teal) + box(6, 7, 2, 3, orange);
  return svg("24 24", `<g transform="${left ? "translate(24) scale(-1 1)" : ""}">` +
    far + near + `<g transform="translate(0 ${bob})">${body}</g></g>`, "robot");
}

function night() {
  let sky = box(48, 10, 16, 20, "#ffe9a4") + box(46, 12, 20, 16, "#ffe9a4");
  for (let i = 0; i < 62; i++) {
    const x = (i * 43) % 214 + 2, y = (i * i * 7 + i * 13) % 45 + 3;
    sky += box(x, y, 1, 1, "#fff8d9");
    if (i % 9 === 3) sky += box(x - 2, y, 5, 1, "#fff8d9") + box(x, y - 2, 1, 5, "#fff8d9");
  }
  for (let layer = 0; layer < 2; layer++) {
    for (let i = 0; i < 18; i++) {
      const x = i * 14 - 6 * layer, y = 36 + (i * 31 + layer * 7) % 24 + layer * 18;
      const color = layer ? "#20234e" : "#464787";
      sky += box(x, y, 15, 86 - y, color) + box(x + 3, y - 3, 9, 3, color);
      if (i % 3 === 1) sky += box(x + 6, y - 11, 2, 9, color);
      for (let j = 0; j < 3; j++) {
        sky += box(x + 2 + j * 4, y + 3, 2, 4, (i + j) % 3 ? "#f5af75" : "#878be2");
      }
    }
  }
  sky += box(0, 85, 222, 15, "#131934") + box(0, 85, 222, 2, "#ffa76f");
  for (let i = 0; i < 12; i++) sky += box(i * 20, 88, 19, 5, "#36385e");
  return svg("222 100", sky, "landscape");
}

function tileArt(tile, open) {
  const yellow = "#ffce5b", dark = "#151e41";
  let drawing = box(11, 11, 2, 2, "#6f85b3");
  if (tile === "#") {
    drawing = box(1, 1, 22, 22, "#7c8cb1") + box(1, 1, 22, 3, "#c2d0eb") +
      box(1, 19, 22, 4, "#536486") + box(1, 12, 22, 1, dark) +
      box(8, 4, 1, 8, dark) + box(16, 13, 1, 6, dark);
  } else if (tile === "B") {
    drawing = box(2, 14, 20, 6, "#bc6226") + box(3, 12, 18, 5, yellow) +
      '<path d="M12 2l2 4h4l-3 3 1 4-4-2-4 2 1-4-3-3h4z" fill="#ffed96"/>';
  } else if (tile === "D" || tile === "O") {
    drawing = box(3, 2, 18, 21, "#54e4c5") + box(6, 5, 12, 18, dark);
    if (open) drawing += '<path fill="#54e4c5" d="M8 12h4V9l5 5-5 5v-3H8z"/>';
    else drawing += box(6, 5, 12, 18, "#33797e") + box(10, 10, 4, 4, dark) +
      box(11, 11, 2, 2, "#33797e") + box(9, 13, 6, 5, yellow);
  } else if (tile === "S") {
    drawing = box(3, 20, 18, 2, "#9eadff");
  }
  return svg("24 24", drawing);
}
