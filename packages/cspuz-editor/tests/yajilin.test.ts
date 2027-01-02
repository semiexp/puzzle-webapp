import { strict as assert } from 'node:assert'
import { test } from 'node:test'
import { applyPointerStroke, edgeNeighbor, extendPath, isClick } from '../src/editor.ts'
import { yajilin } from '../src/puzzles/yajilin.ts'

const empty = yajilin.create({ width: 5, height: 3 })
const a = { x: 0, y: 1 }
const b = { x: 1, y: 1 }
const c = { x: 1, y: 2 }
const d = { x: 2, y: 2 }

test('the first problem click only moves the cursor, the next edits the selected cell', () => {
  const state = yajilin.input(empty, 'problem', b, '1')
  for (const tool of yajilin.tools.problem) {
    for (const cell of [b, c]) {
      const selected = applyPointerStroke(yajilin, state, 'problem', tool.id, a, { path: [cell] })
      assert.equal(selected.state, state)
      assert.deepEqual(selected.cursor, cell)
    }
  }
  const next = applyPointerStroke(yajilin, state, 'problem', 'standard', b, { path: [{ ...b }] })
  assert.deepEqual(next.state.clues[6], { direction: 'up', count: 2 })
})

test('clue counts are limited to half the longer side, rounded down', () => {
  const cell = { x: 0, y: 0 }
  for (const [width, height, limit] of [[5, 3, 2], [3, 8, 4], [3, 21, 10]]) {
    let state = yajilin.create({ width, height })
    for (const digit of String(limit)) {
      state = yajilin.input(state, 'problem', cell, digit)
    }
    assert.deepEqual(state.clues[0], { direction: 'up', count: limit })
    if (limit < 9) assert.equal(yajilin.input(state, 'problem', cell, String(limit + 1)), state)

    const unknown = yajilin.stroke(state, 'problem', 'standard', { path: [cell] }).state
    assert.equal(unknown.clues[0], '?')
    const back = yajilin.stroke(unknown, 'problem', 'number', { path: [cell], rightButton: true }).state
    assert.deepEqual(back, state)
  }
})

test('a short directional drag or an answer click still edits an unselected cell', () => {
  const drag = applyPointerStroke(yajilin, empty, 'problem', 'standard', a, { path: [b], direction: 'left' })
  assert.deepEqual(drag.state.clues[6], { direction: 'left', count: 0 })
  const click = applyPointerStroke(yajilin, empty, 'answer', 'standard', a, { path: [b] })
  assert.equal(click.state.answer[6].mark, 'black')
})

test('answer input waits for release or a different cell even after a directional movement', () => {
  const withinCell = { path: [a], direction: 'right' as const }
  assert.equal(isClick('answer', withinCell), true)
  assert.equal(isClick('problem', withinCell), false)
  const released = applyPointerStroke(yajilin, empty, 'answer', 'standard', a, withinCell)
  assert.equal(released.state.answer[5].mark, 'black')

  const acrossCells = { ...withinCell, path: [a, b] }
  assert.equal(isClick('answer', acrossCells), false)
  const preview = yajilin.stroke(empty, 'answer', 'standard', acrossCells)
  assert.deepEqual(preview.state.answer[5], { right: true })
  assert.deepEqual(preview.state.answer[6], {})
})

test('direction and count edits affect just the starting clue', () => {
  const { state, cursor } = yajilin.stroke(empty, 'problem', 'standard', { path: [a, b], direction: 'right' })
  assert.deepEqual(cursor, a)
  const numbered = yajilin.input(state, 'problem', a, '2')
  const rotated = yajilin.stroke(numbered, 'problem', 'arrow', { path: [a] }).state
  assert.deepEqual(rotated.clues[5], { count: 2, direction: 'down' })
  assert.deepEqual(state.clues[5], { count: 0, direction: 'right' })
  assert.equal(rotated.clues[6], null)
  assert.equal(empty.clues[5], null)
  assert.equal(yajilin.input(rotated, 'problem', a, '?').clues[5], '?')
})

test('a fast stroke draws adjacent segments and tracing backwards removes them', () => {
  const path = extendPath([a], { x: 3, y: 1 })
  assert.deepEqual(path, [a, b, { x: 2, y: 1 }, { x: 3, y: 1 }])
  const drawn = yajilin.stroke(empty, 'answer', 'standard', { path }).state
  const items = yajilin.board(drawn, 'answer').data
  assert.deepEqual(items.map(({ x, y }) => [x, y]), [[2, 3], [4, 3], [6, 3]])
  const erased = yajilin.stroke(drawn, 'answer', 'line', { path: path.toReversed() }).state
  assert.equal(yajilin.board(erased, 'answer').data.length, 0)
  assert.equal(yajilin.board(drawn, 'answer').data.length, 3)
})

test('clicks on either side of an internal edge toggle the same cross', () => {
  for (const tool of ['standard', 'line'] as const) {
    for (const [from, to, point, reverse] of [
      [a, b, { x: 0.95, y: 1.5 }, { x: 1.05, y: 1.5 }],
      [b, c, { x: 1.5, y: 1.95 }, { x: 1.5, y: 2.05 }],
    ] as const) {
      assert.deepEqual(edgeNeighbor(empty, point), to)
      const crossed = yajilin.stroke(empty, 'answer', tool, {
        path: [from], edgeNeighbor: edgeNeighbor(empty, point),
      }).state
      assert.deepEqual(yajilin.board(crossed, 'answer').data.map(e => e.item), ['cross'])
      const erased = yajilin.stroke(crossed, 'answer', tool, {
        path: [to], edgeNeighbor: edgeNeighbor(empty, reverse),
      }).state
      assert.deepEqual(yajilin.board(erased, 'answer').data, [])
    }
  }
  assert.equal(edgeNeighbor(empty, { x: 0.5, y: 1.5 }), undefined)
  assert.equal(edgeNeighbor(empty, { x: 0.01, y: 1.5 }), undefined)
})

test('dragging takes priority over the starting edge and preserves cell marks', () => {
  const white = yajilin.input(empty, 'answer', b, '.')
  const stroke = { path: [b, c], edgeNeighbor: a }
  for (const rightButton of [false, true]) {
    const result = yajilin.stroke(white, 'answer', 'standard', { ...stroke, rightButton }).state
    assert.equal(result.answer[5].right, undefined)
    assert.deepEqual(result.answer[6], { mark: 'white', down: !rightButton })
  }
})

test('crosses toggle on both edge orientations and erase back to unknown', () => {
  const crossed = yajilin.stroke(empty, 'answer', 'standard', { path: [c, b, a], rightButton: true }).state
  assert.deepEqual(crossed.answer[5], { right: false })
  assert.deepEqual(crossed.answer[6], { down: false })
  assert.deepEqual(yajilin.board(crossed, 'answer').data.map(({ x, y, item }) => [x, y, item]), [
    [2, 3, 'cross'], [3, 4, 'cross'],
  ])
  const erased = yajilin.stroke(crossed, 'answer', 'line', { path: [a, b, c], rightButton: true }).state
  assert.equal(JSON.stringify(erased.answer), JSON.stringify(empty.answer))
  const cleared = yajilin.stroke(crossed, 'answer', 'erase', { path: [b] }).state
  assert.equal(JSON.stringify(cleared.answer), JSON.stringify(empty.answer))
  assert.deepEqual(empty.answer[5], {})
})

test('lines and crosses replace each other and erasing only removes the selected kind', () => {
  const line = yajilin.stroke(empty, 'answer', 'standard', { path: [a, b, c] }).state
  const mixed = yajilin.stroke(line, 'answer', 'line', { path: [a, b], rightButton: true }).state
  const erased = yajilin.stroke(mixed, 'answer', 'standard', { path: [a, b, c], rightButton: true }).state
  assert.equal(erased.answer[5].right, undefined)
  assert.equal(erased.answer[6].down, true)
  assert.deepEqual(yajilin.stroke(mixed, 'answer', 'line', { path: [a, b] }).state, line)
})

test('problem mode keeps every answer visible, including under new clues', () => {
  const line = yajilin.stroke(empty, 'answer', 'line', { path: [a, b, c] }).state
  const black = yajilin.stroke(line, 'answer', 'black', { path: [d] }).state
  const answer = yajilin.stroke(black, 'answer', 'white', { path: [a] }).state
  assert.deepEqual(yajilin.board(answer, 'problem'), yajilin.board(answer, 'answer'))

  const numbered = yajilin.input(answer, 'problem', b, '2')
  const overlapped = yajilin.stroke(numbered, 'problem', 'arrow', { path: [d] }).state
  assert.equal(overlapped.answer, answer.answer)
  const items = yajilin.board(overlapped, 'problem').data.map(entry => entry.item)
  assert.equal(items.filter(item => item === 'line').length, 2)
  assert.ok(items.includes('fill'))
  assert.ok(items.includes('smallFilledCircle'))
  const erased = yajilin.stroke(overlapped, 'problem', 'erase', { path: [b, c, d] }).state
  assert.deepEqual(erased, answer)
  assert.deepEqual(yajilin.clear(overlapped, 'problem'), answer)
  assert.deepEqual(yajilin.clear(overlapped, 'answer').clues, overlapped.clues)
})

test('clues block new lines and marks in answer mode', () => {
  const state = yajilin.input(empty, 'problem', b, '0')
  assert.equal(yajilin.stroke(state, 'answer', 'standard', { path: [b] }).state, state)
  assert.equal(yajilin.stroke(state, 'answer', 'line', { path: [a, b, c, d] }).state, state)
  assert.equal(yajilin.input(state, 'answer', b, '2'), state)
})

test('a black cell clears incident lines, leaving unrelated edges intact', () => {
  const line = yajilin.stroke(empty, 'answer', 'line', { path: [a, b, c, d] }).state
  const black = yajilin.stroke(line, 'answer', 'standard', { path: [b] }).state
  assert.equal(black.answer[6].mark, 'black')
  assert.deepEqual(yajilin.board(black, 'answer').data.map(item => item.item), ['fill', 'line'])
  const white = yajilin.stroke(black, 'answer', 'standard', { path: [b] }).state
  assert.equal(white.answer[6].mark, 'white')
  assert.equal(yajilin.stroke(white, 'answer', 'standard', { path: [b] }).state.answer[6].mark, undefined)
})
