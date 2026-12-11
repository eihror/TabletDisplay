import { useEffect, useRef, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { create } from 'zustand'
import { z } from 'zod'
import {
  Activity,
  Cable,
  CircleHelp,
  Cpu,
  LayoutDashboard,
  Monitor,
  Moon,
  PlugZap,
  RefreshCw,
  ScrollText,
  Settings2,
  Sun,
  Tablet,
  Unplug,
} from 'lucide-react'

type Device = { serial: string; state: string; model?: string; product?: string; transport: string }
type MonitorData = {
  id: number
  name: string
  description: string
  width: number
  height: number
  refreshRate: number
  x: number
  y: number
  scale: number
  transform?: number
  virtualOutput: boolean
}
type Dependency = { name: string; available: boolean; path?: string }
type DeviceDetails = {
  serial: string
  manufacturer: string
  model: string
  androidVersion: string
  physicalWidth?: number
  physicalHeight?: number
  densityDpi?: number
  avncInstalled: boolean
}
type LogEntry = { timestampMs: number; level: 'DEBUG' | 'INFO' | 'WARN' | 'ERROR'; message: string }
type Snapshot = {
  platform: string
  devices: Device[]
  monitors: MonitorData[]
  dependencies: Dependency[]
  capabilities: { supportsMirroring: boolean; supportsExtendedDisplay: boolean; supportsTouch: boolean }
  phase: string
  error?: string
  activeOutput?: string
  port?: number
}
type Page = 'dashboard' | 'devices' | 'display' | 'dependencies' | 'logs' | 'settings'
type Preferences = {
  serial: string
  mode: 'extend' | 'mirror'
  sourceOutput: string
  width: number
  height: number
  refreshRate: number
  scale: number
  placement: string
  customX: number
  customY: number
  authConfigPath: string
  autoManageAvnc: boolean
  port: number
}
const defaults: Preferences = {
  serial: '',
  mode: 'extend',
  sourceOutput: '',
  width: 1920,
  height: 1200,
  refreshRate: 60,
  scale: 1.25,
  placement: 'right',
  customX: 0,
  customY: 0,
  authConfigPath: '',
  autoManageAvnc: true,
  port: 5900,
}
function deviceProfiles(): Record<string, Partial<Preferences>> {
  try {
    return JSON.parse(localStorage.getItem('td.deviceProfiles') ?? '{}')
  } catch {
    return {}
  }
}
const requestSchema = z.object({
  serial: z.string().min(1),
  mode: z.enum(['extend', 'mirror']),
  sourceOutput: z.string().min(1),
  width: z.number().int().min(320).max(7680),
  height: z.number().int().min(240).max(4320),
  refreshRate: z.number().int(),
  scale: z.number().positive(),
  placement: z.string(),
  customX: z.number().int().min(-32768).max(32767),
  customY: z.number().int().min(-32768).max(32767),
  authConfigPath: z.string(),
  autoManageAvnc: z.boolean(),
  port: z.number().int().min(1024).max(65535),
})
type Store = {
  page: Page
  setPage: (page: Page) => void
  prefs: Preferences
  setPrefs: (p: Partial<Preferences>) => void
  snapshot: Snapshot | null
  setSnapshot: (s: Snapshot) => void
  busy: boolean
  setBusy: (b: boolean) => void
  logs: string[]
  log: (s: string) => void
}
export const useApp = create<Store>((set) => ({
  page: 'dashboard',
  setPage: (page) => set({ page }),
  prefs: (() => {
    try {
      return { ...defaults, ...JSON.parse(localStorage.getItem('td.prefs') ?? '{}') }
    } catch {
      return defaults
    }
  })(),
  setPrefs: (p) =>
    set((s) => {
      const profiles = deviceProfiles()
      const switching = p.serial !== undefined && p.serial !== s.prefs.serial
      const base = switching ? { ...defaults, sourceOutput: s.prefs.sourceOutput, ...profiles[p.serial!] } : s.prefs
      const prefs = { ...base, ...p }
      localStorage.setItem('td.prefs', JSON.stringify(prefs))
      if (prefs.serial) {
        profiles[prefs.serial] = prefs
        localStorage.setItem('td.deviceProfiles', JSON.stringify(profiles))
      }
      return { prefs }
    }),
  snapshot: null,
  setSnapshot: (snapshot) => set({ snapshot }),
  busy: false,
  setBusy: (busy) => set({ busy }),
  logs: [],
  log: (message) => set((s) => ({ logs: [`${new Date().toLocaleTimeString()}  ${message}`, ...s.logs].slice(0, 200) })),
}))

const labels = {
  dashboard: 'Dashboard',
  devices: 'Dispositivos',
  display: 'Display',
  dependencies: 'Dependências',
  logs: 'Logs',
  settings: 'Configurações',
}
const icons = {
  dashboard: LayoutDashboard,
  devices: Tablet,
  display: Monitor,
  dependencies: Cpu,
  logs: ScrollText,
  settings: Settings2,
}
const activePhases = ['WaitingForClient', 'Connected', 'RecoverableSession']
const presets = [
  { name: 'Productivity', width: 1920, height: 1200, refreshRate: 60, scale: 1.25 },
  { name: 'Full HD', width: 1920, height: 1080, refreshRate: 60, scale: 1 },
  { name: 'Low Bandwidth', width: 1280, height: 800, refreshRate: 30, scale: 1 },
]
function Card({ title, children, className = '' }: { title: string; children: React.ReactNode; className?: string }) {
  return (
    <section className={`card ${className}`}>
      <h2>{title}</h2>
      {children}
    </section>
  )
}
function Status({ good, text }: { good: boolean; text: string }) {
  return (
    <span className={`status ${good ? 'good' : 'bad'}`}>
      <span className="dot" />
      {text}
    </span>
  )
}

function LayoutPreview({
  monitors,
  prefs,
  activeOutput,
  onPosition,
}: {
  monitors: MonitorData[]
  prefs: Preferences
  activeOutput?: string
  onPosition: (x: number, y: number) => void
}) {
  const drag = useRef<{ pointerX: number; pointerY: number; x: number; y: number; scale: number } | null>(null)
  const physical = monitors.filter((monitor) => !monitor.virtualOutput)
  const source = physical.find((monitor) => monitor.name === prefs.sourceOutput) ?? physical[0]
  const currentOutput = monitors.find((monitor) => monitor.name === activeOutput)
  const logical = (monitor: MonitorData) => {
    const rotated = [1, 3, 5, 7].includes(monitor.transform ?? 0)
    return {
      width: Math.ceil((rotated ? monitor.height : monitor.width) / monitor.scale),
      height: Math.ceil((rotated ? monitor.width : monitor.height) / monitor.scale),
    }
  }
  if (!source) return <div className="monitor-preview">Nenhum monitor detectado</div>
  const sourceSize = logical(source)
  const tabletWidth = currentOutput ? logical(currentOutput).width : Math.ceil(prefs.width / prefs.scale)
  const tabletHeight = currentOutput ? logical(currentOutput).height : Math.ceil(prefs.height / prefs.scale)
  const boxes = monitors
    .filter((monitor) => monitor.name !== activeOutput)
    .map((monitor) => ({ ...monitor, ...logical(monitor) }))
  const initial =
    prefs.placement === 'custom'
      ? { x: prefs.customX, y: prefs.customY }
      : ({
          right: { x: source.x + sourceSize.width, y: source.y },
          left: { x: source.x - tabletWidth, y: source.y },
          above: { x: source.x, y: source.y - tabletHeight },
          below: { x: source.x, y: source.y + sourceSize.height },
        }[prefs.placement] ?? { x: source.x, y: source.y })
  const proposed = currentOutput ? { x: currentOutput.x, y: currentOutput.y } : { ...initial }
  if (!currentOutput && prefs.placement !== 'custom') {
    for (let index = 0; index <= boxes.length; index += 1) {
      const collision = boxes.find(
        (box) =>
          proposed.x < box.x + box.width &&
          proposed.x + tabletWidth > box.x &&
          proposed.y < box.y + box.height &&
          proposed.y + tabletHeight > box.y,
      )
      if (!collision) break
      if (prefs.placement === 'right') proposed.x = collision.x + collision.width
      if (prefs.placement === 'left') proposed.x = collision.x - tabletWidth
      if (prefs.placement === 'above') proposed.y = collision.y - tabletHeight
      if (prefs.placement === 'below') proposed.y = collision.y + collision.height
    }
  }
  const all =
    prefs.mode === 'extend'
      ? [...boxes, { x: proposed.x, y: proposed.y, width: tabletWidth, height: tabletHeight }]
      : boxes
  const minX = Math.min(...all.map((box) => box.x))
  const minY = Math.min(...all.map((box) => box.y))
  const maxX = Math.max(...all.map((box) => box.x + box.width))
  const maxY = Math.max(...all.map((box) => box.y + box.height))
  const scale = Math.min(440 / Math.max(1, maxX - minX), 180 / Math.max(1, maxY - minY), 0.16)
  const rect = (x: number, y: number, width: number, height: number) => ({
    left: 20 + (x - minX) * scale,
    top: 20 + (y - minY) * scale,
    width: Math.max(35, width * scale),
    height: Math.max(35, height * scale),
  })
  return (
    <div className="layout-board">
      {boxes.map((monitor) => (
        <div
          className={`layout-monitor ${monitor.name === source.name ? 'source' : ''}`}
          key={monitor.name}
          style={rect(monitor.x, monitor.y, monitor.width, monitor.height)}
        >
          <Monitor size={17} />
          <strong>{monitor.name}</strong>
        </div>
      ))}
      {prefs.mode === 'extend' && (
        <button
          className="layout-monitor tablet-target"
          style={rect(proposed.x, proposed.y, tabletWidth, tabletHeight)}
          aria-label="Arrastar posição do tablet"
          disabled={!!currentOutput}
          onPointerDown={(event) => {
            if (currentOutput) return
            event.currentTarget.setPointerCapture(event.pointerId)
            drag.current = { pointerX: event.clientX, pointerY: event.clientY, x: proposed.x, y: proposed.y, scale }
          }}
          onPointerMove={(event) => {
            if (drag.current)
              onPosition(
                Math.round(drag.current.x + (event.clientX - drag.current.pointerX) / drag.current.scale),
                Math.round(drag.current.y + (event.clientY - drag.current.pointerY) / drag.current.scale),
              )
          }}
          onPointerUp={() => {
            drag.current = null
          }}
          onKeyDown={(event) => {
            const delta = { ArrowLeft: [-10, 0], ArrowRight: [10, 0], ArrowUp: [0, -10], ArrowDown: [0, 10] }[
              event.key as 'ArrowLeft' | 'ArrowRight' | 'ArrowUp' | 'ArrowDown'
            ]
            if (delta) {
              event.preventDefault()
              onPosition(proposed.x + delta[0], proposed.y + delta[1])
            }
          }}
        >
          <Tablet size={17} />
          <strong>Tablet</strong>
        </button>
      )}
    </div>
  )
}

export default function App() {
  const { page, setPage, prefs, setPrefs, snapshot, setSnapshot, busy, setBusy, logs, log } = useApp()
  const [theme, setTheme] = useState(localStorage.getItem('td.theme') ?? 'dark')
  const [query, setQuery] = useState('')
  const [logLevel, setLogLevel] = useState('ALL')
  const [backendLogs, setBackendLogs] = useState<LogEntry[]>([])
  const [binaryDrafts, setBinaryDrafts] = useState<Record<string, string>>({})
  const [details, setDetails] = useState<Record<string, DeviceDetails>>({})
  const [autoReconnect, setAutoReconnect] = useState(localStorage.getItem('td.autoReconnect') === 'true')
  const autoReconnectRef = useRef(autoReconnect)
  const reconnectAfter = useRef(0)
  const refreshRunning = useRef(false)
  const [error, setError] = useState('')
  const refresh = async () => {
    if (refreshRunning.current) return
    refreshRunning.current = true
    try {
      const s = await invoke<Snapshot>('snapshot')
      setSnapshot(s)
      setBackendLogs(await invoke<LogEntry[]>('get_logs'))
      const current = useApp.getState().prefs
      if (!current.serial && s.devices.length) setPrefs({ serial: s.devices[0].serial })
      if (!current.sourceOutput && s.monitors.length)
        setPrefs({ sourceOutput: s.monitors.find((m) => !m.virtualOutput)?.name ?? s.monitors[0].name })
      if (
        autoReconnectRef.current &&
        s.error === 'USB device disconnected' &&
        s.devices.some((d) => d.serial === current.serial && d.state === 'device' && d.transport === 'usb') &&
        Date.now() >= reconnectAfter.current &&
        !useApp.getState().busy
      ) {
        reconnectAfter.current = Date.now() + 10000
        setBusy(true)
        try {
          const request = requestSchema.parse(current)
          setSnapshot(await invoke<Snapshot>('connect', { request }))
          log('INFO Sessão USB restabelecida')
        } catch (e) {
          log(`WARN Reconexão: ${e}`)
        } finally {
          setBusy(false)
        }
      }
    } catch (e) {
      setError(String(e))
      log(`ERROR ${e}`)
    } finally {
      refreshRunning.current = false
    }
  }
  useEffect(() => {
    void refresh()
    const timer = window.setInterval(() => void refresh(), 3000)
    return () => clearInterval(timer)
  }, [])
  useEffect(() => {
    let active = true
    let unlisten: (() => void) | undefined
    void listen('devices-changed', () => void refresh())
      .then((stop) => {
        if (active) unlisten = stop
        else stop()
      })
      .catch((cause) => log(`WARN Monitor ADB: ${cause}`))
    return () => {
      active = false
      unlisten?.()
    }
  }, [])
  useEffect(() => {
    void invoke<Record<string, string>>('get_binary_paths')
      .then(setBinaryDrafts)
      .catch((cause) => log(`WARN Caminhos de binários: ${cause}`))
  }, [])
  useEffect(() => {
    document.documentElement.dataset.theme = theme
    localStorage.setItem('td.theme', theme)
  }, [theme])
  useEffect(() => {
    autoReconnectRef.current = autoReconnect
    localStorage.setItem('td.autoReconnect', String(autoReconnect))
  }, [autoReconnect])
  const connect = async () => {
    setError('')
    const parsed = requestSchema.safeParse(prefs)
    if (!parsed.success) {
      setError('Selecione um dispositivo autorizado e um monitor de origem.')
      return
    }
    setBusy(true)
    log(`INFO Conectando ${prefs.serial} em modo ${prefs.mode}`)
    try {
      setSnapshot(await invoke<Snapshot>('connect', { request: parsed.data }))
      log('INFO WayVNC iniciado e túnel USB criado')
    } catch (e) {
      setError(String(e))
      log(`ERROR ${e}`)
      await refresh()
    } finally {
      setBusy(false)
    }
  }
  const disconnect = async () => {
    setBusy(true)
    try {
      setSnapshot(await invoke<Snapshot>('disconnect'))
      log('INFO Sessão encerrada')
    } catch (e) {
      setError(String(e))
      log(`ERROR ${e}`)
    } finally {
      setBusy(false)
    }
  }
  const launchAvnc = async () => {
    if (!snapshot?.port || !prefs.serial) return
    try {
      await invoke('open_avnc', { serial: prefs.serial, port: snapshot.port })
      log('INFO AVNC aberto no tablet')
    } catch (cause) {
      setError(String(cause))
      log(`ERROR AVNC: ${cause}`)
    }
  }
  const active = snapshot && activePhases.includes(snapshot.phase)
  const vncPort = active ? (snapshot.port ?? prefs.port) : prefs.port
  const selectedDevice = snapshot?.devices.find((d) => d.serial === prefs.serial)
  useEffect(() => {
    if (!prefs.serial || selectedDevice?.state !== 'device' || details[prefs.serial]) return
    let cancelled = false
    void invoke<DeviceDetails>('device_details', { serial: prefs.serial })
      .then((result) => {
        if (!cancelled) setDetails((current) => ({ ...current, [result.serial]: result }))
      })
      .catch((cause) => log(`WARN Detalhes do dispositivo: ${cause}`))
    return () => {
      cancelled = true
    }
  }, [prefs.serial, selectedDevice?.state, details])
  const canConnect =
    !!snapshot?.capabilities.supportsMirroring &&
    snapshot.dependencies.every((d) => d.available) &&
    selectedDevice?.state === 'device' &&
    selectedDevice.transport === 'usb' &&
    !!prefs.sourceOutput
  const tabs = Object.keys(labels) as Page[]
  const mode = (m: 'extend' | 'mirror') => setPrefs({ mode: m })
  const lines = [
    ...backendLogs.map(
      (entry) => `${new Date(entry.timestampMs).toLocaleTimeString()}  ${entry.level}  ${entry.message}`,
    ),
    ...logs,
  ]
  const visibleLines = lines.filter(
    (line) =>
      line.toLowerCase().includes(query.toLowerCase()) && (logLevel === 'ALL' || line.includes(` ${logLevel} `)),
  )
  const clearAllLogs = async () => {
    await invoke('clear_logs')
    setBackendLogs([])
    useApp.setState({ logs: [] })
  }
  const exportLogs = () => {
    const url = URL.createObjectURL(new Blob([visibleLines.join('\n')], { type: 'text/plain;charset=utf-8' }))
    const link = document.createElement('a')
    link.href = url
    link.download = 'tabletdisplay-logs.txt'
    link.click()
    URL.revokeObjectURL(url)
  }
  const saveBinaryPath = async (name: string) => {
    try {
      setBinaryDrafts(await invoke<Record<string, string>>('set_binary_path', { name, path: binaryDrafts[name] ?? '' }))
      log(`INFO Caminho de ${name} atualizado`)
      await refresh()
    } catch (cause) {
      setError(String(cause))
    }
  }
  return (
    <div className="shell">
      <aside className="sidebar">
        <div className="brand">
          <div className="brand-icon">
            <Monitor size={23} />
          </div>
          <div>
            <strong>TabletDisplay</strong>
            <small>USB DISPLAY STUDIO</small>
          </div>
        </div>
        <div className="sidebar-caption">WORKSPACE</div>
        <nav>
          {tabs.map((tab) => {
            const Icon = icons[tab]
            return (
              <button key={tab} className={`nav-item ${page === tab ? 'selected' : ''}`} onClick={() => setPage(tab)}>
                <Icon size={18} />
                <span>{labels[tab]}</span>
              </button>
            )
          })}
        </nav>
        <div className="sidebar-footer">
          <Status good={!!active} text={active ? 'Sessão ativa' : 'Sem conexão'} />
          <small>Linux MVP · Windows planejado</small>
        </div>
      </aside>
      <main>
        <header>
          <div>
            <div className="eyebrow">TABLETDISPLAY / {labels[page].toUpperCase()}</div>
            <h1>{labels[page]}</h1>
          </div>
          <div className="header-actions">
            {(!snapshot || active) && (
              <button
                className="secondary session-stop"
                disabled={busy}
                onClick={() => void disconnect()}
                aria-label="Encerrar sessão"
              >
                <Unplug size={16} />
                {busy ? 'Encerrando...' : 'Encerrar sessão'}
              </button>
            )}
            <button className="icon-button" aria-label="Atualizar" title="Atualizar" onClick={() => void refresh()}>
              <RefreshCw size={18} />
            </button>
            <button
              className="icon-button"
              aria-label="Alternar tema"
              title="Alternar tema"
              onClick={() => setTheme(theme === 'dark' ? 'light' : 'dark')}
            >
              {theme === 'dark' ? <Sun size={18} /> : <Moon size={18} />}
            </button>
            <div className="avatar">TD</div>
          </div>
        </header>
        <div className="content">
          {(error || snapshot?.error) && (
            <div className="alert" role="alert">
              <CircleHelp size={18} />
              {error || snapshot?.error}
              <button onClick={() => setError('')}>×</button>
            </div>
          )}
          {page === 'dashboard' && (
            <>
              <div className="hero">
                <div className="hero-copy">
                  <div className="eyebrow">
                    <span className="pulse" /> USB DISPLAY WORKSPACE
                  </div>
                  <h2>
                    Seu tablet, mais espaço
                    <br />
                    <em>para criar.</em>
                  </h2>
                  <p>Estenda ou espelhe sua área de trabalho usando um cabo USB e o AVNC no Android.</p>
                  <button
                    className="primary"
                    disabled={busy || (!active && !canConnect)}
                    onClick={() => void (active ? disconnect() : connect())}
                  >
                    {active ? <Unplug size={18} /> : <PlugZap size={18} />}{' '}
                    {busy ? 'Aguarde...' : active ? 'Desconectar' : 'Conectar tablet'}
                  </button>
                </div>
                <div className="hero-visual">
                  <div className="screen desktop-screen">
                    <div className="screen-top">
                      <span />
                      <span />
                      <span />
                    </div>
                    <div className="fake-window">
                      <div />
                      <div />
                      <div />
                    </div>
                  </div>
                  <div className="connection-line" />
                  <div className="screen tablet-screen">
                    <div className="tablet-art">
                      <Monitor size={42} />
                      <span>USB DISPLAY</span>
                    </div>
                  </div>
                </div>
              </div>
              <div className="grid three">
                <Card title="Dispositivo">
                  <div className="card-icon">
                    <Tablet size={22} />
                  </div>
                  <strong>{selectedDevice?.model?.replaceAll('_', ' ') ?? 'Nenhum dispositivo'}</strong>
                  <p>{selectedDevice?.serial ?? 'Conecte um Android por USB'}</p>
                  <Status good={selectedDevice?.state === 'device'} text={selectedDevice?.state ?? 'Desconectado'} />
                </Card>
                <Card title="Sessão">
                  <div className="card-icon">
                    <Activity size={22} />
                  </div>
                  <strong>
                    {snapshot?.phase === 'RecoverableSession'
                      ? 'Sessão antiga recuperável'
                      : (snapshot?.phase ?? 'Verificando')}
                  </strong>
                  <p>{active ? `AVNC → 127.0.0.1:${snapshot?.port}` : 'Aguardando conexão'}</p>
                  <Status good={!!active} text={active ? 'Servidor ativo' : 'Inativa'} />
                </Card>
                <Card title="Ambiente">
                  <div className="card-icon">
                    <Cpu size={22} />
                  </div>
                  <strong>
                    {snapshot?.platform === 'linux' ? 'Linux · Hyprland' : (snapshot?.platform ?? 'Verificando')}
                  </strong>
                  <p>
                    {snapshot?.dependencies.filter((d) => d.available).length ?? 0}/{snapshot?.dependencies.length ?? 0}{' '}
                    dependências disponíveis
                  </p>
                  <Status
                    good={!!snapshot?.dependencies.every((d) => d.available)}
                    text={snapshot?.dependencies.every((d) => d.available) ? 'Pronto' : 'Requer atenção'}
                  />
                </Card>
              </div>
              <Card title="Início rápido">
                <div className="steps">
                  <span>
                    01 <b>Conecte o tablet e autorize a depuração USB</b>
                  </span>
                  <span>
                    02 <b>Escolha o modo e a tela de origem em Display</b>
                  </span>
                  <span>
                    03{' '}
                    <b>
                      Toque em Conectar e{' '}
                      {prefs.autoManageAvnc ? 'aguarde o AVNC abrir no tablet' : `abra o AVNC em 127.0.0.1:${vncPort}`}
                    </b>
                  </span>
                </div>
              </Card>
            </>
          )}
          {page === 'devices' && (
            <>
              <div className="section-heading">
                <p>Dispositivos encontrados pelo ADB</p>
                <button className="secondary" onClick={() => void refresh()}>
                  <RefreshCw size={16} /> Atualizar
                </button>
              </div>
              <div className="grid two">
                {snapshot?.devices.map((d) => (
                  <Card key={d.serial} title={d.model?.replaceAll('_', ' ') ?? d.serial}>
                    <div className="device-row">
                      <div className="device-art">
                        <Tablet size={42} />
                      </div>
                      <div>
                        <Status good={d.state === 'device'} text={d.state} />
                        <p>Serial: {d.serial}</p>
                        <p>Produto: {d.product ?? 'Não informado'}</p>
                        <p>Transporte: {d.transport.toUpperCase()}</p>
                        {details[d.serial] && (
                          <>
                            <p>Fabricante: {details[d.serial].manufacturer}</p>
                            <p>Android: {details[d.serial].androidVersion}</p>
                            <p>
                              Resolução: {details[d.serial].physicalWidth ?? '?'} ×{' '}
                              {details[d.serial].physicalHeight ?? '?'}
                            </p>
                            <p>Densidade: {details[d.serial].densityDpi ?? '?'} dpi</p>
                            <p>AVNC: {details[d.serial].avncInstalled ? 'Instalado' : 'Não encontrado'}</p>
                          </>
                        )}
                      </div>
                    </div>
                    <button className="secondary" onClick={() => setPrefs({ serial: d.serial })}>
                      {prefs.serial === d.serial ? 'Selecionado' : 'Selecionar'}
                    </button>
                    {active &&
                      snapshot?.phase !== 'RecoverableSession' &&
                      prefs.serial === d.serial &&
                      details[d.serial]?.avncInstalled && (
                        <button className="secondary" onClick={() => void launchAvnc()}>
                          Abrir AVNC
                        </button>
                      )}
                  </Card>
                ))}
                {!snapshot?.devices.length && (
                  <Card title="Nenhum dispositivo">
                    <p>Conecte o tablet por USB, habilite a depuração e confirme a autorização no Android.</p>
                  </Card>
                )}
              </div>
            </>
          )}
          {page === 'display' && (
            <div className="grid display-grid">
              <Card title="Configuração da sessão">
                <label>Perfil</label>
                <select
                  value=""
                  onChange={(e) => {
                    if (e.target.value === 'native') {
                      const device = details[prefs.serial]
                      if (device?.physicalWidth && device.physicalHeight)
                        setPrefs({
                          width: device.physicalWidth,
                          height: device.physicalHeight,
                          refreshRate: 60,
                          scale: 1.25,
                        })
                    } else {
                      const preset = presets.find((item) => item.name === e.target.value)
                      if (preset) setPrefs(preset)
                    }
                  }}
                >
                  <option value="">Escolher perfil</option>
                  {presets.map((preset) => (
                    <option key={preset.name} value={preset.name}>
                      {preset.name}
                    </option>
                  ))}
                  <option value="native" disabled={!details[prefs.serial]?.physicalWidth}>
                    Native Resolution
                  </option>
                </select>
                <label>Modo</label>
                <div className="segmented">
                  <button
                    className={prefs.mode === 'extend' ? 'on' : ''}
                    disabled={!snapshot?.capabilities.supportsExtendedDisplay}
                    onClick={() => mode('extend')}
                  >
                    Estender
                  </button>
                  <button
                    className={prefs.mode === 'mirror' ? 'on' : ''}
                    disabled={!snapshot?.capabilities.supportsMirroring}
                    onClick={() => mode('mirror')}
                  >
                    Espelhar
                  </button>
                </div>
                <label>Dispositivo USB</label>
                <select value={prefs.serial} onChange={(e) => setPrefs({ serial: e.target.value })}>
                  <option value="">Selecione</option>
                  {snapshot?.devices.map((d) => (
                    <option key={d.serial} value={d.serial}>
                      {d.model ?? d.serial} · {d.serial}
                    </option>
                  ))}
                </select>
                <label>Monitor de origem</label>
                <select value={prefs.sourceOutput} onChange={(e) => setPrefs({ sourceOutput: e.target.value })}>
                  <option value="">Selecione</option>
                  {snapshot?.monitors
                    .filter((m) => !m.virtualOutput)
                    .map((m) => (
                      <option key={m.name} value={m.name}>
                        {m.description || m.name} · {m.name}
                      </option>
                    ))}
                </select>
                <div className="field-grid">
                  <div>
                    <label>Largura</label>
                    <input
                      type="number"
                      min="320"
                      max="7680"
                      value={prefs.width}
                      onChange={(e) => setPrefs({ width: Number(e.target.value) })}
                    />
                  </div>
                  <div>
                    <label>Altura</label>
                    <input
                      type="number"
                      min="240"
                      max="4320"
                      value={prefs.height}
                      onChange={(e) => setPrefs({ height: Number(e.target.value) })}
                    />
                  </div>
                </div>
                <div className="field-grid">
                  <div>
                    <label>Escala</label>
                    <select value={prefs.scale} onChange={(e) => setPrefs({ scale: Number(e.target.value) })}>
                      {[1, 1.25, 1.5, 1.75, 2].map((v) => (
                        <option key={v} value={v}>
                          {v * 100}%
                        </option>
                      ))}
                    </select>
                  </div>
                  <div>
                    <label>Refresh do monitor</label>
                    <select
                      value={prefs.refreshRate}
                      onChange={(e) => setPrefs({ refreshRate: Number(e.target.value) })}
                    >
                      {[30, 60, 90, 120].map((v) => (
                        <option key={v} value={v}>
                          {v} Hz
                        </option>
                      ))}
                    </select>
                  </div>
                </div>
                <label>Posição relativa</label>
                <select value={prefs.placement} onChange={(e) => setPrefs({ placement: e.target.value })}>
                  {[
                    ['right', 'Direita'],
                    ['left', 'Esquerda'],
                    ['above', 'Acima'],
                    ['below', 'Abaixo'],
                    ['custom', 'Personalizada'],
                  ].map(([v, t]) => (
                    <option key={v} value={v}>
                      {t}
                    </option>
                  ))}
                </select>
                {prefs.placement === 'custom' && (
                  <div className="field-grid">
                    <div>
                      <label>X lógico</label>
                      <input
                        type="number"
                        value={prefs.customX}
                        onChange={(event) => setPrefs({ customX: Number(event.target.value) })}
                      />
                    </div>
                    <div>
                      <label>Y lógico</label>
                      <input
                        type="number"
                        value={prefs.customY}
                        onChange={(event) => setPrefs({ customY: Number(event.target.value) })}
                      />
                    </div>
                  </div>
                )}
                <p className="muted">
                  A taxa configurada do monitor pode ser diferente do FPS transmitido pelo WayVNC.
                </p>
                <div className="session-controls">
                  <button
                    className={active ? 'secondary session-stop' : 'primary'}
                    disabled={busy || (!active && !canConnect)}
                    onClick={() => void (active ? disconnect() : connect())}
                  >
                    {active ? <Unplug size={17} /> : <PlugZap size={17} />}
                    {busy ? 'Aguarde...' : active ? 'Desconectar tablet' : 'Conectar tablet'}
                  </button>
                  {active && <span className="muted">Sessão ativa em 127.0.0.1:{snapshot?.port}</span>}
                </div>
              </Card>
              <div>
                <Card title="Layout detectado">
                  <LayoutPreview
                    monitors={snapshot?.monitors ?? []}
                    prefs={prefs}
                    activeOutput={snapshot?.activeOutput}
                    onPosition={(customX, customY) => setPrefs({ placement: 'custom', customX, customY })}
                  />
                  <p className="muted">
                    {active && snapshot?.activeOutput
                      ? 'Layout em uso. Desconecte para alterar a posição do tablet.'
                      : 'Arraste o tablet ou use as setas do teclado. As posições usam coordenadas lógicas.'}
                  </p>
                </Card>
                <Card title="Cliente Android">
                  <div className="instruction">
                    <Cable size={22} />
                    <div>
                      <strong>AVNC via USB</strong>
                      <p>
                        {prefs.autoManageAvnc
                          ? 'Ao conectar, o TabletDisplay abre o AVNC automaticamente pelo USB. Ao desconectar pela GUI, fecha o AVNC que abriu.'
                          : 'Após conectar, crie uma conexão no AVNC manualmente.'}{' '}
                        Host <code>127.0.0.1</code>, porta <code>{vncPort}</code>. Não é necessário Wi-Fi.
                      </p>
                      {active && snapshot?.phase !== 'RecoverableSession' && details[prefs.serial]?.avncInstalled && (
                        <button className="secondary" onClick={() => void launchAvnc()}>
                          Abrir sessão no AVNC
                        </button>
                      )}
                    </div>
                  </div>
                </Card>
              </div>
            </div>
          )}
          {page === 'dependencies' && (
            <Card title="Ferramentas do sistema">
              <p>Instale as dependências do seu sistema antes de iniciar uma sessão.</p>
              {snapshot?.dependencies.map((d) => (
                <div className="dep-row" key={d.name}>
                  <div>
                    <strong>{d.name}</strong>
                    <small>{d.path ?? 'Não encontrado no PATH'}</small>
                    <div className="binary-field">
                      <input
                        aria-label={`Caminho personalizado de ${d.name}`}
                        placeholder="Caminho personalizado (opcional)"
                        value={binaryDrafts[d.name] ?? ''}
                        onChange={(event) =>
                          setBinaryDrafts((current) => ({ ...current, [d.name]: event.target.value }))
                        }
                      />
                      <button className="secondary" onClick={() => void saveBinaryPath(d.name)}>
                        Salvar
                      </button>
                    </div>
                  </div>
                  <Status good={d.available} text={d.available ? 'Disponível' : 'Ausente'} />
                </div>
              ))}
              <div className="hint">
                Arch Linux: <code>sudo pacman -S wayvnc android-tools android-udev</code>
              </div>
            </Card>
          )}
          {page === 'logs' && (
            <Card title="Atividade da interface">
              <div className="section-heading">
                <input placeholder="Pesquisar logs" value={query} onChange={(e) => setQuery(e.target.value)} />
                <select aria-label="Nível" value={logLevel} onChange={(e) => setLogLevel(e.target.value)}>
                  <option value="ALL">Todos</option>
                  <option value="DEBUG">DEBUG</option>
                  <option value="INFO">INFO</option>
                  <option value="WARN">WARN</option>
                  <option value="ERROR">ERROR</option>
                </select>
                <button
                  className="secondary"
                  onClick={() => void navigator.clipboard.writeText(visibleLines.join('\n'))}
                >
                  Copiar
                </button>
                <button className="secondary" onClick={exportLogs}>
                  Exportar
                </button>
                <button className="secondary" onClick={() => void clearAllLogs()}>
                  Limpar
                </button>
              </div>
              <div className="log-list">
                {visibleLines.map((line, index) => (
                  <div key={index}>{line}</div>
                ))}
                {!lines.length && <p>As operações de sessão e mensagens do WayVNC aparecerão aqui.</p>}
              </div>
            </Card>
          )}
          {page === 'settings' && (
            <div className="grid two">
              <Card title="Preferências">
                <label>Tema</label>
                <select value={theme} onChange={(e) => setTheme(e.target.value)}>
                  <option value="dark">Escuro</option>
                  <option value="light">Claro</option>
                </select>
                <label>Porta VNC</label>
                <input
                  type="number"
                  min="1024"
                  max="65535"
                  value={prefs.port}
                  onChange={(e) => setPrefs({ port: Number(e.target.value) })}
                />
                <label>Configuração TLS do WayVNC (opcional)</label>
                <input
                  value={prefs.authConfigPath}
                  placeholder="Caminho absoluto do arquivo de configuração"
                  onChange={(e) => setPrefs({ authConfigPath: e.target.value })}
                />
                <p className="muted">
                  O arquivo deve ativar autenticação e configurar certificado TLS. A senha fica no arquivo escolhido por
                  você e não é copiada para o TabletDisplay.
                </p>
                <p className="muted">As preferências são salvas neste computador.</p>
                <label className="check-row">
                  <input
                    type="checkbox"
                    checked={prefs.autoManageAvnc}
                    onChange={(e) => setPrefs({ autoManageAvnc: e.target.checked })}
                  />{' '}
                  Abrir e fechar AVNC automaticamente
                </label>
                <p className="muted">
                  Ao desconectar, o Android encerra todo o AVNC. Se o cabo for retirado antes, não é possível enviar o
                  comando de fechamento naquele momento. Alterações nesta opção valem para a próxima conexão.
                </p>
                <label className="check-row">
                  <input type="checkbox" checked={autoReconnect} onChange={(e) => setAutoReconnect(e.target.checked)} />{' '}
                  Reconectar automaticamente após retorno do USB
                </label>
              </Card>
              <Card title="Estado dos backends">
                <div className="dep-row">
                  <strong>Linux · Hyprland / WayVNC</strong>
                  <Status
                    good={snapshot?.platform === 'linux'}
                    text={snapshot?.platform === 'linux' ? 'Disponível' : 'Indisponível'}
                  />
                </div>
                <div className="dep-row">
                  <strong>Windows</strong>
                  <Status good={false} text="Não implementado" />
                </div>
                <div className="dep-row">
                  <strong>Touch real e áudio</strong>
                  <Status good={false} text="Não disponível" />
                </div>
              </Card>
            </div>
          )}
        </div>
      </main>
    </div>
  )
}
