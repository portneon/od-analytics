import axios from 'axios'
import type { ApiError, ApiSuccess } from '@/types/api'

// In the desktop build, Tauri's Rust side injects window.__API_BASE_URL__ (via
// initialization_script, before any page script runs) pointing at the backend sidecar's
// actual port, which is chosen at runtime and can't be baked in at build time like
// VITE_API_BASE_URL is for the web deployment.
export const apiClient = axios.create({
  baseURL: window.__API_BASE_URL__ || import.meta.env.VITE_API_BASE_URL || 'http://localhost:8000/api/v1',
})

export class ApiRequestError extends Error {
  code: string
  constructor(code: string, message: string) {
    super(message)
    this.code = code
  }
}

export async function apiGet<T>(url: string, params?: Record<string, unknown>): Promise<T> {
  const res = await apiClient.get<ApiSuccess<T> | ApiError>(url, { params })
  return unwrap(res.data)
}

export async function apiGetWithMeta<T>(url: string, params?: Record<string, unknown>): Promise<{ data: T; meta: Record<string, unknown> }> {
  const res = await apiClient.get<ApiSuccess<T> | ApiError>(url, { params })
  if (!res.data.success) throw new ApiRequestError(res.data.error.code, res.data.error.message)
  return { data: res.data.data, meta: res.data.meta }
}

export async function apiPost<T>(url: string, body?: unknown, config?: Record<string, unknown>): Promise<T> {
  const res = await apiClient.post<ApiSuccess<T> | ApiError>(url, body, config)
  return unwrap(res.data)
}

function unwrap<T>(payload: ApiSuccess<T> | ApiError): T {
  if (!payload.success) throw new ApiRequestError(payload.error.code, payload.error.message)
  return payload.data
}
