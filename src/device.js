// Some Band 11 firmwares return the placeholder 0.0.0. Treat that as unknown.
// When metadata is missing, kern_open still verifies the actual view size.
export function supported(info) {
  if (!info) return false
  const w = Number(info.screenWidth), h = Number(info.screenHeight)
  if ((w > 0 && w !== 212) || (h > 0 && h !== 520)) return false
  const name = (String(info.product || '') + ' ' + String(info.model || '')).toLowerCase()
  if (/nfc|q66tc|q66gl|\bpro\b|陶瓷/.test(name)) return false
  const band = name.match(/(?:band|手环)\s*(\d+)/)
  if (band && band[1] !== '11') return false
  const product = name.match(/(?:^|[. _-])([a-z]\d{2})(?:cn|gl)?(?=$|[. _-])/)
  if (product && product[1] !== 'q66') return false
  const known = !!band || !!product
  if (!known && (w !== 212 || h !== 520)) return false
  const version = String(info.osVersionName || '').trim()
  if (!version || /^0(?:\.0)+$/.test(version)) return true
  return /(^|[^0-9.])4\.100\.211($|[^0-9.])/.test(version)
}
