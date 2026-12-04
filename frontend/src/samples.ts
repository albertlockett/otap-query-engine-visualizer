// Built-in sample batches and default expressions, one per signal.
//
// The data shapes are standard OTLP/JSON, encoded to protobuf in the browser before being sent
// to the backend. Default queries are scalar expressions the backend can plan and trace.

import type { Signal } from './types'

export interface Sample {
  query: string
  data: unknown
}

export const SAMPLES: Record<Signal, Sample> = {
  logs: {
    query: 'severity_number > 9',
    data: {
      resourceLogs: [
        {
          resource: { attributes: [{ key: 'service.name', value: { stringValue: 'my.service' } }] },
          scopeLogs: [
            {
              scope: { name: 'my.library', version: '1.0.0' },
              logRecords: [
                {
                  timeUnixNano: '1544712660300000000',
                  observedTimeUnixNano: '1544712660300000000',
                  severityNumber: 10,
                  severityText: 'Information',
                  body: { stringValue: 'Example log record' },
                  attributes: [
                    { key: 'string.attribute', value: { stringValue: 'some string' } },
                    { key: 'int.attribute', value: { intValue: '10' } },
                  ],
                },
                {
                  timeUnixNano: '1544712661000000000',
                  observedTimeUnixNano: '1544712661000000000',
                  severityNumber: 17,
                  severityText: 'Error',
                  body: { stringValue: 'Something went wrong' },
                  attributes: [{ key: 'error.type', value: { stringValue: 'RuntimeException' } }],
                },
                {
                  timeUnixNano: '1544712662000000000',
                  observedTimeUnixNano: '1544712662000000000',
                  severityNumber: 5,
                  severityText: 'Debug',
                  body: { stringValue: 'Debug details' },
                  attributes: [{ key: 'component', value: { stringValue: 'http-handler' } }],
                },
              ],
            },
          ],
        },
      ],
    },
  },
  traces: {
    query: 'name == "server-span"',
    data: {
      resourceSpans: [
        {
          resource: { attributes: [{ key: 'service.name', value: { stringValue: 'my.service' } }] },
          scopeSpans: [
            {
              scope: { name: 'my.library', version: '1.0.0' },
              spans: [
                {
                  traceId: 'AAAAAAAAAAAAAAAAAAAAAA==',
                  spanId: 'AAAAAAAAAAE=',
                  name: 'server-span',
                  kind: 2,
                  startTimeUnixNano: '1544712660000000000',
                  endTimeUnixNano: '1544712661000000000',
                  attributes: [{ key: 'my.span.attr', value: { stringValue: 'some value' } }],
                },
                {
                  traceId: 'AAAAAAAAAAAAAAAAAAAAAA==',
                  spanId: 'AAAAAAAAAAI=',
                  parentSpanId: 'AAAAAAAAAAE=',
                  name: 'client-call',
                  kind: 3,
                  startTimeUnixNano: '1544712660100000000',
                  endTimeUnixNano: '1544712660900000000',
                  attributes: [{ key: 'http.method', value: { stringValue: 'GET' } }],
                },
              ],
            },
          ],
        },
      ],
    },
  },
  metrics: {
    query: 'name == "my.counter"',
    data: {
      resourceMetrics: [
        {
          resource: { attributes: [{ key: 'service.name', value: { stringValue: 'my.service' } }] },
          scopeMetrics: [
            {
              scope: { name: 'my.library', version: '1.0.0' },
              metrics: [
                {
                  name: 'my.counter',
                  unit: '1',
                  description: 'I am a Counter',
                  sum: {
                    aggregationTemporality: 1,
                    isMonotonic: true,
                    dataPoints: [
                      {
                        asDouble: 5,
                        startTimeUnixNano: '1544712660300000000',
                        timeUnixNano: '1544712660300000000',
                        attributes: [{ key: 'my.counter.attr', value: { stringValue: 'some value' } }],
                      },
                    ],
                  },
                },
                {
                  name: 'my.gauge',
                  unit: '1',
                  description: 'I am a Gauge',
                  gauge: {
                    dataPoints: [
                      {
                        asDouble: 10,
                        timeUnixNano: '1544712660300000000',
                        attributes: [{ key: 'my.gauge.attr', value: { stringValue: 'some value' } }],
                      },
                    ],
                  },
                },
              ],
            },
          ],
        },
      ],
    },
  },
}
