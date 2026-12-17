import type { DiagnosticLogLine } from '../api/diagnostics'
import type { LogFilter } from '../types'

export const MAX_LOG_LINES = 8000

export interface StoredLogLine extends DiagnosticLogLine {
  timestamp: string
  index: number
}

function problem(line: DiagnosticLogLine): boolean {
  return line.level === 'warn' || line.level === 'error'
}

// Count the retained history independently of the current search. Absolute
// indices let a filtered view evict rows even when no new lines match.
export class LogBuffer {
  private readonly slots: (StoredLogLine | undefined)[] = new Array(MAX_LOG_LINES)
  private head = 0
  private size = 0

  get length(): number { return this.size }

  at(index: number): StoredLogLine | undefined {
    if (index < 0 || index >= this.size || !Number.isInteger(index)) return undefined
    return this.slots[(this.head + index) % MAX_LOG_LINES]
  }

  // Copy only for explicit snapshot operations (e.g. clipboard), not for painting.
  get lines(): StoredLogLine[] {
    return Array.from({ length: this.size }, (_, index) => this.at(index)!)
  }
  readonly counts: Record<LogFilter, number> = { all: 0, game: 0, shaders: 0, launcher: 0, problems: 0 }
  nextIndex = 0

  private count(line: DiagnosticLogLine, delta: number): void {
    this.counts.all += delta
    this.counts[line.category] += delta
    if (problem(line)) this.counts.problems += delta
  }

  append(batch: DiagnosticLogLine[], timestamp: string): void {
    // A burst larger than the entire history only needs its final window.
    const skip = Math.max(0, batch.length - MAX_LOG_LINES)
    this.nextIndex += skip
    for (let i = skip; i < batch.length; i++) {
      const line = batch[i]
      const slot = (this.head + this.size) % MAX_LOG_LINES
      if (this.size === MAX_LOG_LINES) {
        this.count(this.slots[slot]!, -1)
        this.head = (this.head + 1) % MAX_LOG_LINES
      } else {
        this.size++
      }
      this.slots[slot] = { ...line, timestamp, index: this.nextIndex++ }
      this.count(line, 1)
    }
  }
}

export function logSearch(query: string): RegExp | undefined {
  // Treat paths, brackets and other punctuation literally. Use the same
  // Unicode-aware comparison for filtering and highlighting.
  return query ? new RegExp(query.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'), 'iu') : undefined
}

export function matchesLog(line: StoredLogLine, filter: LogFilter, search?: RegExp): boolean {
  const included = filter === 'problems' ? problem(line) : filter === 'all' || filter === line.category
  return included && (!search || search.test(line.text))
}
