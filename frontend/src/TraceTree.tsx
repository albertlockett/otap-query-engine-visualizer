import { useState } from 'react'

import type { RuntimeResult, TraceNode } from './types'

/** Renders a trace as a tree of collapsible nodes. */
export function TraceTree({ root }: { root: TraceNode }) {
  return (
    <div className="tree">
      <Node node={root} depth={0} />
    </div>
  )
}

function Node({ node, depth }: { node: TraceNode; depth: number }) {
  const [open, setOpen] = useState(true)
  const hasChildren = node.children.length > 0

  return (
    <div className="node">
      <div className="node-row" style={{ paddingLeft: `${depth * 1.25}rem` }}>
        <button
          className="toggle"
          onClick={() => setOpen((v) => !v)}
          disabled={!hasChildren}
          aria-label={open ? 'collapse' : 'expand'}
        >
          {hasChildren ? (open ? '\u25be' : '\u25b8') : '\u00b7'}
        </button>
        <span className="kind">{node.kind}</span>
        {node.scope && <span className="scope">{node.scope}</span>}
        {node.runtime && <RuntimeBadge runtime={node.runtime} />}
      </div>

      {node.eval && (
        <div className="detail" style={{ paddingLeft: `${depth * 1.25 + 2.1}rem` }}>
          {node.eval.logicalExpr && <code className="expr">{node.eval.logicalExpr}</code>}
          <div className="flags">
            <span className="flag">{node.eval.kind}</span>
            {node.eval.shortCircuit && (
              <span className="flag">short-circuit: {node.eval.shortCircuit}</span>
            )}
            {node.eval.alignChildrenToRecord !== undefined && (
              <span className="flag">align: {String(node.eval.alignChildrenToRecord)}</span>
            )}
          </div>
        </div>
      )}

      {open && hasChildren && (
        <div className="children">
          {node.children.map((child) => (
            <Node key={child.id} node={child} depth={depth + 1} />
          ))}
        </div>
      )}
    </div>
  )
}

function RuntimeBadge({ runtime }: { runtime: RuntimeResult }) {
  const { resultKind, valuePreview, rowCount, passCount } = runtime
  const isBool = passCount !== undefined
  const tone = isBool ? (passCount && passCount > 0 ? 'pass' : 'fail') : 'neutral'

  return (
    <span className={`runtime ${tone}`} title={valuePreview}>
      <span className="rk">{resultKind}</span>
      <span className="preview">{valuePreview}</span>
      {rowCount !== undefined && <span className="count">{rowCount} rows</span>}
      {passCount !== undefined && <span className="count">{passCount} pass</span>}
    </span>
  )
}
