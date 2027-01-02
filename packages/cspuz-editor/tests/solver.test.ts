import { strict as assert } from 'node:assert'
import { test, type TestContext } from 'node:test'
import { yajilin } from '../src/puzzles/yajilin.ts'
import { createSolverClient } from '../src/solver/client.ts'
import { solveRequest } from '../src/solver/protocol.ts'
import { updateJob } from '../src/solver/useSolver.ts'

const board = yajilin.create({ width: 3, height: 2 })
const cell = { x: 0, y: 0 }

function requestFor(state: typeof board, includeAnswer = false) {
  return JSON.stringify(solveRequest(yajilin.solver, state, includeAnswer))
}

test('a problem edit cancels a one-time solve and discards completed results', () => {
  const pending = { mode: 'once', request: requestFor(board) } as const
  const completed = { ...pending, result: { status: 'unsatisfiable' } } as const
  const edited = yajilin.input(board, 'problem', cell, '?')
  const resized = yajilin.create({ width: 2, height: 3 })
  assert.equal(updateJob(pending, requestFor(edited)), null)
  assert.equal(updateJob(completed, requestFor(edited)), null)
  assert.equal(updateJob(completed, requestFor(resized)), null)
})

test('one-time results survive only edits that leave the solve conditions unchanged', () => {
  const marked = yajilin.input(board, 'answer', cell, 'x')
  const job = {
    mode: 'once',
    request: requestFor(board),
    result: { status: 'solved', unique: true, facts: {} },
  } as const
  assert.equal(updateJob(job, requestFor(marked)), job)
  assert.equal(updateJob(job, requestFor(board, true)), null)
  const withAnswer = { ...job, request: requestFor(board, true) }
  assert.equal(updateJob(withAnswer, requestFor(marked, true)), null)
})

test('only automatic solving requests a new solution after an edit', () => {
  const job = {
    mode: 'auto',
    request: requestFor(board),
    result: { status: 'unsatisfiable' },
  } as const
  const request = requestFor(yajilin.input(board, 'problem', cell, '?'))
  assert.equal(updateJob(job, requestFor(board)), job)
  assert.deepEqual(updateJob(job, request), { mode: 'auto', request })
})

test('manual answers only affect the request when opted in', () => {
  const marked = yajilin.input(board, 'answer', cell, 'x')
  const request = solveRequest(yajilin.solver, marked, false)
  assert.deepEqual(request, {
    operation: 'solve',
    puzzle: 'yajilin',
    input: { width: 3, height: 2, clues: board.clues },
  })
  assert.deepEqual(request, solveRequest(yajilin.solver, board, false))
  assert.deepEqual(solveRequest(yajilin.solver, marked, true).input, marked)
  assert.equal(marked.answer[0].mark, 'black')
})

test('manual crosses are optional constraints and take precedence over the solver overlay', () => {
  const path = [{ x: 1, y: 0 }, cell, { x: 0, y: 1 }]
  const crossed = yajilin.stroke(board, 'answer', 'standard', { path, rightButton: true }).state
  assert.equal(requestFor(crossed), requestFor(board))
  assert.deepEqual(JSON.parse(requestFor(crossed, true)).input.answer[0], { right: false, down: false })
  assert.deepEqual(yajilin.solver.overlay(crossed, {
    black: [[null, null, null], [null, null, null]],
    horizontal: [[true, null], [null, null]],
    vertical: [[false, null, null]],
  }), [])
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

function mockWorkers(t: TestContext) {
  const original = globalThis.Worker
  const workers: TestWorker[] = []
  class TestWorker {
    stopped = false
    requests: string[] = []
    onmessage?: (event: { data: number }) => void
    onerror?: (event: { message: string }) => void
    constructor() { workers.push(this) }
    postMessage(request: string) { this.requests.push(request) }
    terminate() { this.stopped = true }
  }
  globalThis.Worker = TestWorker as unknown as typeof Worker
  const client = createSolverClient()
  t.after(() => {
    client.dispose()
    if (original) globalThis.Worker = original
    else Reflect.deleteProperty(globalThis, 'Worker')
  })
  return { client, workers }
}

test('completed requests reuse the worker even after effect cleanup', (t) => {
  const { client, workers } = mockWorkers(t)
  const responses: unknown[] = []
  const cleanup = client.startRequest('first', result => responses.push(result))
  workers[0].onmessage?.({ data: 1 })
  cleanup()
  client.startRequest('second', result => responses.push(result))
  cleanup()
  workers[0].onmessage?.({ data: 2 })
  assert.deepEqual(responses, [1, 2])
  assert.equal(workers.length, 1)
  assert.deepEqual(workers[0].requests, ['first', 'second'])
  assert.equal(workers[0].stopped, false)
  client.dispose()
  assert.equal(workers[0].stopped, true)
})

test('cancelled workers cannot publish a stale response', (t) => {
  const { client, workers } = mockWorkers(t)
  const responses: unknown[] = []
  const cancel = client.startRequest('first', result => responses.push(result))
  cancel()
  client.startRequest('second', result => responses.push(result))
  workers[1].onmessage?.({data: 2})
  workers[0].onmessage?.({data: 1})
  assert.deepEqual(responses, [2])
  assert.equal(workers[0].stopped, true)
  assert.equal(workers[1].stopped, false)
})

test('a worker error does not prevent the next request from starting', (t) => {
  const { client, workers } = mockWorkers(t)
  const responses: unknown[] = []
  client.startRequest('first', result => responses.push(result))
  workers[0].onerror?.({ message: 'failed' })
  assert.equal(workers[0].stopped, true)
  client.startRequest('second', result => responses.push(result))
  workers[1].onmessage?.({ data: 2 })
  assert.deepEqual(responses, [{ status: 'error', message: 'failed' }, 2])
})
