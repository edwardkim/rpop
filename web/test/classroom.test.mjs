import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { runInNewContext } from 'node:vm';

// Load the same classic script that the offline classroom page uses.
const source = readFileSync(new URL('../public/learn/rules.js', import.meta.url), 'utf8');
const { exampleRoom, start, move, readRoom } = runInNewContext(
  source + '\n({ exampleRoom, start, move, readRoom })'
);

function walk(arrows, room = exampleRoom) {
  return [...arrows].reduce((robot, arrow) => move(room, robot, arrow), start(room));
}

test('the worksheet routes stop before the wall and the closed door', () => {
  const wall = walk('→→');
  assert.deepEqual([wall.x, wall.y], [2, 2]);
  assert.match(wall.blocked, /벽/);

  const door = walk('↑→→→↓→→→');
  assert.deepEqual([door.x, door.y, door.open, door.won], [6, 2, false, false]);
  assert.match(door.blocked, /문.*발판/);
});

test('the switch opens the door for the rest of the trip and arrival ends the game', () => {
  assert.equal(walk('↓→').open, false);
  assert.equal(walk('↓→→').open, true);
  const winner = walk('↓→→→↑→→→');
  assert.deepEqual([winner.x, winner.y, winner.open, winner.won], [7, 2, true, true]);
  assert.equal(move(exampleRoom, winner, '←'), winner);
  assert.equal(start(exampleRoom).open, false);
});

test('changing D to O makes the upper route work without stepping on the switch', () => {
  const room = readRoom('....#..\r\ns.#...o\r\n..b.#..\r\n');
  assert.equal(start(room).open, true);
  assert.equal(walk('↑→→→↓→→→', room).won, true);
});

test('leaving the room keeps the robot in place until a valid move', () => {
  for (const [path, x, y] of [['←', 1, 2], ['↑↑', 1, 1], ['↓↓', 1, 3], ['↑→→→↓→→↑→→', 7, 1]]) {
    const robot = walk(path);
    assert.deepEqual([robot.x, robot.y], [x, y]);
    assert.match(robot.blocked, /방 밖/);
  }
  assert.deepEqual(walk('←→'), walk('→'));
});

test('four successful moves repeat the first drawing, and turning mirrors it', () => {
  let robot = start(exampleRoom);
  const poses = [];
  for (const arrow of '→→←↓→') {
    robot = move(exampleRoom, robot, arrow);
    poses.push([robot.frame, robot.left]);
  }
  // The second arrow hits a wall. A vertical step keeps the last facing.
  assert.deepEqual(poses, [[1, false], [1, false], [2, true], [3, true], [0, false]]);
});

test('room plans need three rows of seven, fixed endpoints, valid tiles and one switch', () => {
  assert.deepEqual(readRoom(exampleRoom.join('\n')), exampleRoom);
  for (const plan of [
    'S.....D\n...B...', '......\nS.....D\n...B...',
    '.......\n.S....D\n...B...', '.......\nS....D.\n...B...', '.......\nS..?..D\n...B...',
    '.......\nS.....D\n.......', '...B...\nS.....D\n...B...',
  ]) assert.throws(() => readRoom(plan), /주세요|써요/);
});
