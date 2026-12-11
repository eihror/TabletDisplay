// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { invoke } from '@tauri-apps/api/core'
import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import App, { useApp } from './App'

vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn(async () => () => {}) }))

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(async (command: string) =>
    command === 'get_binary_paths'
      ? {}
      : command === 'get_logs'
        ? []
        : command === 'clear_logs'
          ? undefined
          : {
              platform: 'linux',
              devices: [],
              monitors: [],
              dependencies: [
                { name: 'adb', available: true },
                { name: 'hyprctl', available: true },
                { name: 'wayvnc', available: true },
              ],
              capabilities: { supportsMirroring: true, supportsExtendedDisplay: true, supportsTouch: false },
              phase: 'Idle',
            },
  ),
}))

beforeEach(() => {
  localStorage.clear()
  useApp.setState({ page: 'dashboard', snapshot: null, busy: false })
})
afterEach(cleanup)

test('requires an authorized USB device before connecting', async () => {
  render(<App />)
  await waitFor(() => expect(screen.getByText('3/3 dependências disponíveis')).toBeTruthy())
  expect((screen.getByRole('button', { name: 'Conectar tablet' }) as HTMLButtonElement).disabled).toBe(true)
  expect(screen.getByText('Conecte o tablet e autorize a depuração USB')).toBeTruthy()
})

test('allows disconnecting an active session from Display', async () => {
  const activeSnapshot = {
    platform: 'linux',
    devices: [{ serial: 'tablet123', state: 'device', model: 'Tablet', transport: 'usb' }],
    monitors: [
      {
        id: 1,
        name: 'eDP-1',
        description: 'Internal display',
        width: 1920,
        height: 1200,
        refreshRate: 60,
        x: 0,
        y: 0,
        scale: 1,
        virtualOutput: false,
      },
      {
        id: 2,
        name: 'TD-old',
        description: '',
        width: 1920,
        height: 1080,
        refreshRate: 60,
        x: 1920,
        y: 0,
        scale: 1,
        virtualOutput: true,
      },
      {
        id: 3,
        name: 'TD-current',
        description: '',
        width: 1280,
        height: 800,
        refreshRate: 30,
        x: 1920,
        y: 0,
        scale: 1,
        virtualOutput: true,
      },
    ],
    dependencies: [
      { name: 'adb', available: true },
      { name: 'hyprctl', available: true },
      { name: 'wayvnc', available: true },
    ],
    capabilities: { supportsMirroring: true, supportsExtendedDisplay: true, supportsTouch: false },
    phase: 'WaitingForClient',
    activeOutput: 'TD-current',
    port: 5900,
  }
  vi.mocked(invoke).mockImplementation(async (command) => {
    if (command === 'get_binary_paths') return {}
    if (command === 'get_logs') return []
    if (command === 'device_details') return { serial: 'tablet123', avncInstalled: false }
    if (command === 'disconnect') return { ...activeSnapshot, phase: 'Disconnected', port: undefined }
    return activeSnapshot
  })

  render(<App />)
  await waitFor(() => expect(screen.getByRole('button', { name: 'Encerrar sessão' })).toBeTruthy())
  fireEvent.click(screen.getByRole('button', { name: 'Display' }))
  expect(screen.getByRole('button', { name: 'Encerrar sessão' })).toBeTruthy()
  expect(screen.getByText('TD-old')).toBeTruthy()
  expect((screen.getByRole('button', { name: 'Arrastar posição do tablet' }) as HTMLButtonElement).disabled).toBe(true)
  fireEvent.click(screen.getByRole('button', { name: 'Desconectar tablet' }))
  await waitFor(() => expect(invoke).toHaveBeenCalledWith('disconnect'))
  await waitFor(() => expect(screen.queryByRole('button', { name: 'Desconectar tablet' })).toBeNull())
  expect(screen.queryByRole('button', { name: 'Encerrar sessão' })).toBeNull()
})

test('keeps emergency session control available while status is loading', async () => {
  vi.mocked(invoke).mockImplementation(async (command) => {
    if (command === 'snapshot') return new Promise(() => {})
    if (command === 'get_binary_paths') return {}
    if (command === 'disconnect') {
      return {
        platform: 'linux',
        devices: [],
        monitors: [],
        dependencies: [],
        capabilities: { supportsMirroring: false, supportsExtendedDisplay: false, supportsTouch: false },
        phase: 'Disconnected',
      }
    }
    return []
  })

  render(<App />)
  fireEvent.click(screen.getByRole('button', { name: 'Encerrar sessão' }))
  await waitFor(() => expect(invoke).toHaveBeenCalledWith('disconnect'))
  await waitFor(() => expect(screen.queryByRole('button', { name: 'Encerrar sessão' })).toBeNull())
})

test('offers disconnect for a recoverable legacy session', async () => {
  const snapshot = {
    platform: 'linux',
    devices: [{ serial: 'tablet123', state: 'device', transport: 'usb' }],
    monitors: [],
    dependencies: [],
    capabilities: { supportsMirroring: true, supportsExtendedDisplay: true, supportsTouch: false },
    phase: 'RecoverableSession',
    activeOutput: 'TD-old',
    port: 5900,
  }
  vi.mocked(invoke).mockImplementation(async (command) => {
    if (command === 'get_binary_paths') return {}
    if (command === 'get_logs') return []
    if (command === 'device_details') return { serial: 'tablet123', avncInstalled: false }
    if (command === 'disconnect')
      return { ...snapshot, phase: 'Disconnected', activeOutput: undefined, port: undefined }
    return snapshot
  })

  render(<App />)
  await waitFor(() => expect(screen.getByText('Sessão antiga recuperável')).toBeTruthy())
  fireEvent.click(screen.getByRole('button', { name: 'Encerrar sessão' }))
  await waitFor(() => expect(invoke).toHaveBeenCalledWith('disconnect'))
})

test('persists the AVNC automation setting', async () => {
  vi.mocked(invoke).mockImplementation(async (command) => {
    if (command === 'get_binary_paths') return {}
    if (command === 'get_logs') return []
    return {
      platform: 'linux',
      devices: [],
      monitors: [],
      dependencies: [],
      capabilities: { supportsMirroring: false, supportsExtendedDisplay: false, supportsTouch: false },
      phase: 'Idle',
    }
  })
  useApp.setState({ prefs: { ...useApp.getState().prefs, autoManageAvnc: true } })

  render(<App />)
  fireEvent.click(screen.getByRole('button', { name: 'Configurações' }))
  const setting = screen.getByRole('checkbox', { name: 'Abrir e fechar AVNC automaticamente' }) as HTMLInputElement
  expect(setting.checked).toBe(true)
  fireEvent.click(setting)
  expect(setting.checked).toBe(false)
  expect(JSON.parse(localStorage.getItem('td.prefs') ?? '{}').autoManageAvnc).toBe(false)
})
