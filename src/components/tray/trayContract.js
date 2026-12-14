/**
 * HEY Tray Contract — Native Payload Contract
 *
 * The web layer is the single source of truth for tray icon state.
 * The native layer renders exactly what this module emits; it never infers meaning.
 *
 * Contract guarantees:
 *  - Pure, deterministic output (pass `now` for reproducible payloads).
 *  - Defensive normalization (bad input never reaches native).
 *  - Stable, additive-only payload shape (versioned).
 */

export const TRAY_CONTRACT_VERSION = 1

export const TRAY_ICON_STATES = Object.freeze([
  'idle',
  'working',
  'waiting',
  'offline',
  'relay-off',
  'error',
])

export const TRAY_MENU_ITEM_TYPES = Object.freeze(['action', 'separator', 'checkbox', 'submenu'])

export const TRAY_ICON_SIZES = Object.freeze({
  windows: Object.freeze({ width: 16, height: 16, scale: 1 }),
  macos: Object.freeze({ width: 18, height: 18, scale: 2 }),
  linux: Object.freeze({ width: 22, height: 22, scale: 1 }),
})

export const TRAY_GLYPHS = Object.freeze({
  idle: 'circle',
  working: 'loader',
  waiting: 'clock',
  offline: 'cloud-off',
  'relay-off': 'plug-zap-off',
  error: 'alert-triangle',
})

export const TRAY_STATE_TOOLTIP = Object.freeze({
  idle: 'HEY — ready',
  working: 'HEY — working…',
  waiting: 'HEY — waiting…',
  offline: 'HEY — offline',
  'relay-off': 'HEY — relay paused',
  error: 'HEY — error',
})

export const MAX_BADGE_VALUE = 99

/**
 * Maps tray state → badge tone (color theme for the numeric badge).
 * Tones: translucent fill, 1px inner highlight, blurred backdrop, soft shadow.
 */
const STATE_TONE = Object.freeze({
  idle: 'neutral',
  working: 'info',
  waiting: 'warning',
  offline: 'neutral',
  'relay-off': 'warning',
  error: 'danger',
})

/**
 * Color tone mapping: fill/stroke/text for light/dark appearance.
 * Each tone provides: fill (background), stroke (inner highlight),
 * text (badge number color), plus dark variants.
 */
const BADGE_TONES = Object.freeze({
  neutral: {
    fill: 'rgba(120,120,128,0.72)',
    fillDark: 'rgba(80,80,96,0.85)',
    stroke: 'rgba(255,255,255,0.45)',
    strokeDark: 'rgba(200,200,220,0.6)',
    text: '#ffffff',
  },
  info: {
    fill: 'rgba(96,165,255,0.72)',
    fillDark: 'rgba(60,130,220,0.85)',
    stroke: 'rgba(255,255,255,0.5)',
    strokeDark: 'rgba(200,230,255,0.7)',
    text: '#ffffff',
  },
  warning: {
    fill: 'rgba(255,183,75,0.72)',
    fillDark: 'rgba(220,150,40,0.85)',
    stroke: 'rgba(255,255,255,0.5)',
    strokeDark: 'rgba(255,230,180,0.7)',
    text: '#000000',
  },
  danger: {
    fill: 'rgba(255,85,85,0.72)',
    fillDark: 'rgba(220,55,55,0.85)',
    stroke: 'rgba(255,255,255,0.5)',
    strokeDark: 'rgba(255,180,180,0.7)',
    text: '#ffffff',
  },
})

/**
 * Animation hints per state. Respects `prefers-reduced-motion`.
 * 'Infinity' iterations → continuous; reduced-motion → 3 iterations or null.
 */
const ANIMATION_BY_STATE = Object.freeze({
  working: { type: 'rotation', duration: 1000, easing: 'linear', iterations: 3 },
  waiting: { type: 'pulse', duration: 1600, easing: 'ease-in-out', iterations: 3 },
  error: { type: 'pulse', duration: 800, easing: 'ease-out', iterations: 3 },
})

/**
 * Resolves the glyph for a given state. If `glyph` is explicitly provided
 * and is a non-empty string, use it; otherwise fall back to TRAY_GLYPHS[state].
 */
export function resolveGlyph(state, glyph) {
  if (typeof glyph === 'string' && glyph.length > 0) return glyph
  return TRAY_GLYPHS[state] || TRAY_GLYPHS.idle
}

/**
 * Formats a badge number. Values > MAX_BADGE_VALUE become '99+'.
 * 0 or null → null (no badge displayed).
 */
export function formatBadge(value) {
  if (value === null || value === undefined) return null
  if (typeof value !== 'number') return String(value)
  if (value > MAX_BADGE_VALUE) return '99+'
  return String(value)
}

/**
 * Creates icon data with Liquid Glass badge styling, animation hints,
 * and reduced-motion respect. Returns a plain object compatible with
 * the native tray renderer.
 *
 * Fields returned: state, glyph, animating, badge, tooltip, ariaLabel,
 * animation, badgeStyle, size.
 */
export function createIconData(iconState, options = {}) {
  const { state, glyph, animating, badge, tooltip: tooltipOverride } = iconState || {}
  const safeState = TRAY_ICON_STATES.includes(state) ? state : 'idle'
  const theme = options.theme === 'dark' ? 'dark' : 'light'
  const reducedMotion = options.reducedMotion === true

  const toneKey = STATE_TONE[safeState] || 'neutral'
  const tone = BADGE_TONES[toneKey]
  const isDark = theme === 'dark'

  // Animation: respect reduced-motion
  let animation = null
  if (!reducedMotion) {
    const animSpec = ANIMATION_BY_STATE[safeState]
    if (animSpec) {
      animation = {
        type: animSpec.type,
        duration: animSpec.duration,
        easing: animSpec.easing,
        iterations: animSpec.iterations,
      }
    }
  }

  // Tooltip: use override or default
  const tooltip = typeof tooltipOverride === 'string' ? tooltipOverride : TRAY_STATE_TOOLTIP[safeState]

  // ARIA label for accessibility
  const ariaLabel = `HEY — ${TRAY_STATE_TOOLTIP[safeState]}`

  // Glass badge style: translucent fill, 1px inner highlight stroke,
  // blurred backdrop, soft drop shadow, rounded pill, tabular numerals
  const badgeStyle = {
    background: isDark ? tone.fillDark : tone.fill,
    color: tone.text,
    border: `1px solid ${isDark ? tone.strokeDark : tone.stroke}`,
    backdropFilter: 'blur(8px) saturate(180%)',
    webkitBackdropFilter: 'blur(8px) saturate(180%)',
    boxShadow: 'inset 0 1px 0 rgba(255,255,255,0.55), 0 1px 3px rgba(0,0,0,0.28)',
    minWidth: 16,
    height: 16,
    padding: '0 4px',
    borderRadius: 8,
    fontSize: 10,
    fontWeight: 600,
    fontVariantNumeric: 'tabular-nums',
    letterSpacing: '-0.01em',
    display: 'inline-flex',
    alignItems: 'center',
    justifyContent: 'center',
    lineHeight: 1,
  }

  return {
    state: safeState,
    glyph: resolveGlyph(safeState, glyph),
    animating: Boolean(animating),
    badge: formatBadge(badge),
    tooltip,
    ariaLabel,
    animation,
    badgeStyle,
    size: TRAY_ICON_SIZES[options.platform] || TRAY_ICON_SIZES.windows,
  }
}

/**
 * Normalizes menu items for tray rendering.
 * - Validates type against TRAY_MENU_ITEM_TYPES (defaults to 'action')
 * - Ensures every item has an `id` (generated if missing)
 * - Collapses consecutive separators
 * - Trims leading/trailing separators
 * - Normalizes booleans: enabled, checked, danger
 * - Recursively normalizes submenu children
 *
 * Returns a plain array suitable for payload mapping.
 */
export function normalizeMenuItems(menuItems) {
  if (!Array.isArray(menuItems)) return []

  const out = []
  for (const raw of menuItems) {
    if (!raw || typeof raw !== 'object') continue

    const type = TRAY_MENU_ITEM_TYPES.includes(raw.type) ? raw.type : 'action'

    if (type === 'separator') {
      // Skip if already the last item and it's a separator (collapse)
      if (out.length > 0 && out[out.length - 1].type === 'separator') continue
      // Skip leading separator
      if (out.length === 0) continue
      out.push({
        type: 'separator',
        id: raw.id || `sep-${out.length}`,
        enabled: raw.enabled !== false,
        danger: raw.danger === true,
      })
      continue
    }

    const item = {
      id: String(raw.id ?? `menu-${out.length}`),
      label: typeof raw.label === 'string' ? raw.label : '',
      action: typeof raw.action === 'string' ? raw.action : '',
      type,
      enabled: raw.enabled !== false,
      checked: raw.checked === true,
      danger: raw.danger === true,
      accelerator: typeof raw.accelerator === 'string' ? raw.accelerator : null,
      icon: raw.icon || getActionIcon(raw.action),
      children: type === 'submenu' ? normalizeMenuItems(raw.children) : undefined,
    }
    out.push(item)
  }

  // Trim trailing separators
  while (out.length > 0 && out[out.length - 1].type === 'separator') out.pop()
  // Trim leading separators
  while (out.length > 0 && out[0].type === 'separator') out.shift()

  return out
}

/**
 * Maps a normalized menu item to the native payload shape.
 * Drops `children` for non-submenu items; preserves all other fields.
 */
function toPayloadMenuItem(item) {
  const payload = {
    id: item.id,
    label: item.label,
    action: item.action,
    type: item.type,
    enabled: item.enabled,
    checked: item.checked,
    danger: item.danger,
    accelerator: item.accelerator,
    icon: item.icon,
  }
  if (item.type === 'submenu' && item.children) payload.children = item.children
  return payload
}

/**
 * Creates a tray payload from the current tray state and menu items.
 * Options: now (timestamp), theme (light/dark), platform (os), reducedMotion.
 *
 * Guarantees: versioned contract, finite timestamp, normalized menu,
 * and stable icon data.
 */
export function createTrayPayload(trayState, menuItems, options = {}) {
  const { now = Date.now(), theme = 'auto', platform = 'darwin', reducedMotion = false } = options

  const icon = createIconData(trayState.icon, {
    theme,
    platform,
    reducedMotion,
  })

  const menu = normalizeMenuItems(menuItems).map(toPayloadMenuItem)

  return {
    version: TRAY_CONTRACT_VERSION,
    timestamp: now,
    platform,
    theme,
    icon,
    menu,
    meta: { contract: 'hey.tray', generatedBy: 'web' },
  }
}

/**
 * Validates a tray payload against the current contract.
 * Returns `{ valid: true }` or `{ valid: false, errors: [...] }`.
 * Checks: payload shape, version, timestamp, icon, menu items (type,
 * label, action, enabled, checked, danger, id for separators).
 */
export function validateTrayPayload(payload) {
  const errors = []

  if (!payload || typeof payload !== 'object' || Array.isArray(payload)) {
    return { valid: false, errors: ['Payload must be an object'] }
  }

  if (payload.version !== TRAY_CONTRACT_VERSION) {
    errors.push(`Unsupported contract version: ${payload.version}`)
  }

  if (
    typeof payload.timestamp !== 'number' ||
    !Number.isFinite(payload.timestamp)
  ) {
    errors.push('timestamp must be a finite number')
  }

  // Validate icon
  if (
    !payload.icon ||
    typeof payload.icon !== 'object' ||
    Array.isArray(payload.icon)
  ) {
    errors.push('icon must be an object')
  } else {
    const requiredIconFields = ['state', 'glyph', 'badge', 'tooltip', 'ariaLabel']
    for (const field of requiredIconFields) {
      if (!(field in payload.icon)) {
        errors.push(`icon.${field} is required`)
      }
    }
    // Validate badge is integer or null
    if (payload.icon.badge !== null && typeof payload.icon.badge !== 'number') {
      errors.push('icon.badge must be a number or null')
    }
  }

  // Validate menu array
  if (!Array.isArray(payload.menu)) {
    errors.push('menu must be an array')
  } else {
    const seenIds = new Set()
    for (let i = 0; i < payload.menu.length; i++) {
      const item = payload.menu[i]
      if (!item || typeof item !== 'object' || Array.isArray(item)) {
        errors.push(`menu[${i}] must be an object`)
        continue
      }

      const type = item.type
      if (type && !TRAY_MENU_ITEM_TYPES.includes(type)) {
        errors.push(`menu[${i}].type must be one of: ${TRAY_MENU_ITEM_TYPES.join(', ')}`)
      }

      // Separators must have an id
      if (type === 'separator' && (!item.id || typeof item.id !== 'string')) {
        errors.push(`menu[${i}].separator must have a string id`)
      }

      // Check label and action are strings when present
      if (item.label !== undefined && typeof item.label !== 'string') {
        errors.push(`menu[${i}].label must be a string`)
      }
      if (item.action !== undefined && typeof item.action !== 'string') {
        errors.push(`menu[${i}].action must be a string`)
      }

      // Check enabled/checked/danger are booleans
      if (item.enabled !== undefined && typeof item.enabled !== 'boolean') {
        errors.push(`menu[${i}].enabled must be a boolean`)
      }
      if (item.checked !== undefined && typeof item.checked !== 'boolean') {
        errors.push(`menu[${i}].checked must be a boolean`)
      }
      if (item.danger !== undefined && typeof item.danger !== 'boolean') {
        errors.push(`menu[${i}].danger must be a boolean`)
      }

      // Dedupe id check for non-separator items
      if (item.id && type !== 'separator') {
        if (seenIds.has(item.id)) {
          errors.push(`Duplicate menu id: ${item.id}`)
        }
        seenIds.add(item.id)
      }
    }
  }

  return { valid: errors.length === 0, errors }
}

/**
 * Throws if a tray payload is invalid. Useful for developer-side asserts.
 * @param {object} payload - The payload to validate
 * @throws {Error} If payload is invalid, message is the joined errors list
 */
export function assertTrayPayload(payload) {
  const result = validateTrayPayload(payload)
  if (!result.valid) {
    throw new Error('Invalid tray payload: ' + result.errors.join('; '))
  }
}

/**
 * Quick check: determines if a value looks like a valid tray payload object.
 * Returns true/false. Does not verify contract version or deep schema.
 */
export function isTrayPayload(value) {
  return (
    value != null &&
    typeof value === 'object' &&
    !Array.isArray(value) &&
    'version' in value &&
    'timestamp' in value &&
    'icon' in value &&
    'menu' in value
  )
}

/**
 * Returns the default tooltip for a given tray state.
 * Used by createIconData and standalone.
 */
export function getTrayA11yLabel(state) {
  return `HEY — ${TRAY_STATE_TOOLTIP[state] || TRAY_STATE_TOOLTIP.idle}`
}

/**
 * Helper to get action icon from action string
 */
function getActionIcon(action) {
  if (!action) return null
  const iconMap = {
    'show': 'eye',
    'hide': 'eye-off',
    'settings': 'settings',
    'quit': 'x',
    'restart': 'rotate-cw',
    'logs': 'terminal',
    'devtools': 'code',
  }
  return iconMap[action] || null
}