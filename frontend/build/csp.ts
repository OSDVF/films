import { createHash } from 'node:crypto'

import type { Plugin } from 'vite'

/** CSP directives in declaration order: name -> source expressions. */
export type Directives = Record<string, string[]>

/** Serialize directives into a CSP header value. */
function serialize(directives: Directives): string {
  return Object.entries(directives)
    .map(([directive, values]) =>
      values.length === 0 ? directive : `${directive} ${values.join(' ')}`,
    )
    .join('; ')
}

/** `'sha256-...'` sources for inline scripts, the way browsers hash them. */
function inlineScriptHashes(html: string): string[] {
  const hashes = new Set<string>()
  for (const [, attrs = '', body = ''] of html.matchAll(/<script([^>]*)>([\s\S]*?)<\/script>/gi)) {
    if (/\bsrc\s*=/i.test(attrs) || body.trim() === '') continue
    hashes.add(`'sha256-${createHash('sha256').update(body).digest('base64')}'`)
  }
  return [...hashes]
}

export interface CspOptions {
  /** Injected as a `<meta>` tag into the built HTML. */
  production: Directives
  /** Sent as a header by the dev server. */
  development: Directives
}

/**
 * Content Security Policy for the app: a strict policy in the built HTML and
 * a dev-friendly header during `vite dev`.
 *
 * Inline scripts are hashed at build time, so the production policy stays
 * strict without a nonce or a per-request server.
 */
export function csp(options: CspOptions): Plugin {
  const development = serialize(options.development)

  return {
    name: 'films:csp',
    transformIndexHtml: {
      order: 'post',
      handler(html, ctx) {
        // Dev responses get the policy as a header (below); a stricter meta
        // tag here would additionally apply and could block Vite's inline
        // dev scripts.
        if (ctx.server) return

        const directives: Directives = Object.fromEntries(
          Object.entries(options.production).map(([name, values]) => [name, [...values]]),
        )
        const hashes = inlineScriptHashes(html)
        if (hashes.length > 0) {
          for (const name of ['script-src', 'script-src-elem']) {
            directives[name]?.push(...hashes)
          }
        }

        return [
          {
            tag: 'meta',
            attrs: {
              'http-equiv': 'Content-Security-Policy',
              content: serialize(directives),
            },
            injectTo: 'head-prepend',
          },
        ]
      },
    },
    configureServer(server) {
      server.middlewares.use((_req, res, next) => {
        res.setHeader('Content-Security-Policy', development)
        next()
      })
    },
  }
}
