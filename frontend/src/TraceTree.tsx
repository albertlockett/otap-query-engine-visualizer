import { type ReactNode, useState } from 'react'

import type { LeafDetail, RuntimeResult, TraceNode } from './types'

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
  const indent = `${depth * 1.25}rem`
  const fieldIndent = `${depth * 1.25 + 2.1}rem`

  return (
    <div className={`node${node.failed ? ' node-failed' : ''}`}>
      <div className="node-row" style={{ paddingLeft: indent }}>
        <button
          className="toggle"
          onClick={() => setOpen((v) => !v)}
          disabled={!hasChildren}
          aria-label={open ? 'collapse' : 'expand'}
        >
          {hasChildren ? (open ? '\u25be' : '\u25b8') : '\u00b7'}
        </button>
        <span className="kind">{node.kind}</span>
        {node.eval && <span className="leaf-kind">{node.eval.kind}</span>}
        {node.failed && <span className="failed-tag">failed here</span>}
      </div>

      <div className="fields" style={{ paddingLeft: fieldIndent }}>
        {node.scope && (
          <Field label="Scope">
            <span className="scope">{node.scope}</span>
          </Field>
        )}

        {node.eval?.logicalExpr && (
          <Field label="Expression">
            <code className="expr">{node.eval.logicalExpr}</code>
          </Field>
        )}

        {node.runtime && (
          <Field label="Result">
            <RuntimeBadge runtime={node.runtime} />
          </Field>
        )}

        {node.eval && <LeafFlags eval={node.eval} />}
      </div>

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

/** A labeled row: a caption on the left and its value on the right. */
function Field({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="field">
      <span className="field-label">{label}</span>
      <span className="field-value">{children}</span>
    </div>
  )
}

/** Renders a leaf's join flags and projection/eval options as a labeled "Properties" row. */
function LeafFlags({ eval: leaf }: { eval: LeafDetail }) {
  const o = leaf.options
  const hasAny =
    leaf.shortCircuit !== undefined ||
    leaf.alignChildrenToRecord !== undefined ||
    leaf.defaultNullChildren !== undefined ||
    o !== undefined
  if (!hasAny) return null

  return (
    <Field label="Properties">
      <div className="flags">
        {leaf.shortCircuit && <span className="flag">short-circuit: {leaf.shortCircuit}</span>}
        {leaf.alignChildrenToRecord !== undefined && (
          <BoolFlag label="align children to record" on={leaf.alignChildrenToRecord} />
        )}
        {leaf.defaultNullChildren !== undefined && (
          <BoolFlag label="default null children" on={leaf.defaultNullChildren} />
        )}
        {o && (
          <>
            <BoolFlag label="downcast dicts" on={o.downcastDicts} />
            <BoolFlag label="sanitize dicts" on={o.sanitizeDicts} />
            <BoolFlag label="default null columns" on={o.defaultNullColumns} />
            <BoolFlag label="anyval as struct" on={o.evalAnyvalAsStruct} />
            <BoolFlag label="attr key case-sensitive" on={o.attrKeyCaseSensitive} />
            <BoolFlag label="missing data passes" on={o.missingDataPasses} />
          </>
        )}
      </div>
    </Field>
  )
}

/** A boolean property badge, highlighted when on and dimmed when off. */
function BoolFlag({ label, on }: { label: string; on: boolean }) {
  return (
    <span className={`flag bool ${on ? 'on' : 'off'}`}>
      <span className="mark">{on ? '\u2713' : '\u00d7'}</span>
      {label}
    </span>
  )
}

function RuntimeBadge({ runtime }: { runtime: RuntimeResult }) {
  const { resultKind, valuePreview, rowCount, passCount } = runtime

  return (
    <span className="runtime" title={valuePreview}>
      <span className="rk">{resultKind}</span>
      <span className="preview">{valuePreview}</span>
      {rowCount !== undefined && <span className="count">{rowCount} rows</span>}
      {passCount !== undefined && <span className="count">{passCount} pass</span>}
    </span>
  )
}
