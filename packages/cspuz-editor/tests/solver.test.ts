import { strict as assert } from 'node:assert'
import { test } from 'node:test'
import { yajilin } from '../src/puzzles/yajilin.ts'
import { startRequest } from '../src/solver/client.ts'
import { solveRequest } from '../src/solver/protocol.ts'

const board = yajilin.create({ width: 3, height: 2 })
const cell = { x: 0, y: 0 }

test('manual answers only affect the request when opted in', () => {
  const marked = yajilin.input(board, 'answer', cell, 'x')
  const request = solveRequest(yajilin.solver, marked, false)
  assert.deepEqual(request, {
    version: 1,
    operation: 'solve',
    puzzle: 'yajilin',
    input: { width: 3, height: 2, clues: board.clues },
  })
  assert.deepEqual(request, solveRequest(yajilin.solver, board, false))
  assert.deepEqual(solveRequest(yajilin.solver, marked, true).input, marked)
  assert.equal(marked.answer[0].mark, 'black')
})

test('the overlay distinguishes unknown facts, absent edges and both line orientations', () => {
  const facts = {
    black: [[false, false, true], [false, false, null]],
    horizontal: [[true, false], [null, null]],
    vertical: [[true, null, false]],
  }
  const before = structuredClone(board)
  const items = yajilin.solver.overlay(board, facts)
  assert.deepEqual(items?.map(({x, y, item}) => [x, y, item]), [
    [2, 1, 'line'], [1, 2, 'line'], [4, 1, 'cross'], [5, 1, 'fill'],
    [5, 2, 'cross'], [3, 3, 'smallFilledCircle'],
  ])
  assert.deepEqual(board, before)
  assert.equal(yajilin.solver.overlay(board, { ...facts, horizontal: [] }), null)
  const clue = yajilin.input(board, 'problem', cell, '?')
  const visible = yajilin.solver.overlay(clue, facts)
  assert.equal(visible?.some(({item}) => item === 'line'), false)
})

test('cancelled workers cannot publish a stale response', (t) => {
  const original = globalThis.Worker
  const workers: TestWorker[] = []
  class TestWorker {
    stopped = false
    onmessage?: (event: { data: number }) => void
    postMessage() { workers.push(this) }
    terminate() { this.stopped = true }
  }
  globalThis.Worker = TestWorker as unknown as typeof Worker
  t.after(() => {
    if (original) globalThis.Worker = original
    else Reflect.deleteProperty(globalThis, 'Worker')
  })
  const responses: unknown[] = []
  const cancel = startRequest('first', result => responses.push(result))
  cancel()
  startRequest('second', result => responses.push(result))
  workers[1].onmessage?.({data: 2})
  workers[0].onmessage?.({data: 1})
  assert.deepEqual(responses, [2])
  assert.ok(workers.every(worker => worker.stopped))
})
