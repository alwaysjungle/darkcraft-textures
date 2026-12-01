"""Plan <-> image camera helpers for the Area 2 breakdowns. Plan: x east, y north, z up. Image: native px, origin top-left."""
import numpy as np

def lookat(cam, at, fov_y, W, H):
    c = np.array(cam, float); f = np.array(at, float) - c; f /= np.linalg.norm(f)
    r = np.cross(f, [0, 0, 1.0]); r /= np.linalg.norm(r); u = np.cross(r, f)
    R = np.stack([r, -u, f]); t = -R @ c; fpx = (H / 2) / np.tan(np.radians(fov_y) / 2)
    K = np.array([[fpx, 0, W / 2], [0, fpx, H / 2], [0, 0, 1]])
    return {'R': R, 't': t, 'K': K, 'C': c, 'fov_y': fov_y, 'size': [W, H]}

def project(cm, P):
    P = np.atleast_2d(np.asarray(P, float)); X = (cm['R'] @ P.T).T + cm['t']
    uv = (cm['K'] @ X.T).T; return uv[:, :2] / uv[:, 2:3], X[:, 2]

def ray_to_plane(cm, uv, z=None, plane=None):
    """Back-project image points to the horizontal plane z (or plane=(n, d) with n.p = d). Returns plan points."""
    uv = np.atleast_2d(np.asarray(uv, float)); Kinv = np.linalg.inv(cm['K'])
    d = (cm['R'].T @ (Kinv @ np.c_[uv, np.ones(len(uv))].T)).T; C = cm['C']
    n, dd = (np.array([0, 0, 1.0]), z) if plane is None else (np.asarray(plane[0], float), plane[1])
    s = (dd - C @ n) / (d @ n); return C + d * s[:, None]

def from_fit(fit):
    import cv2
    R, _ = cv2.Rodrigues(np.array(fit['rvec'])); t = np.array(fit['tvec']).ravel(); W, H = fit['image_size']
    K = np.array([[fit['focal_px'], 0, W / 2], [0, fit['focal_px'], H / 2], [0, 0, 1]])
    return {'R': R, 't': t, 'K': K, 'C': -R.T @ t, 'size': [W, H]}


# ---- matched plate camera (process step 6): yaw/pitch/roll, focal px and lens shift, fitted to the plan's fixed features
def ypr_R(yaw, pitch, roll):
    f = np.array([np.cos(pitch) * np.cos(yaw), np.cos(pitch) * np.sin(yaw), np.sin(pitch)])
    r = np.cross(f, [0, 0, 1.0]); r /= np.linalg.norm(r); u = np.cross(r, f); c, s = np.cos(roll), np.sin(roll)
    return np.stack([c * r + s * u, -(-s * r + c * u), f])          # rows: image right, image down, forward

def matched(m):
    """m: dict with C, yaw, pitch, roll, f, shift_px, size. Returns the cm dict used by project/ray helpers."""
    W, H = m.get('size', [2752, 1536]); f = m['f']; sx, sy = m['shift_px']
    K = np.array([[f, 0, W / 2 + sx], [0, f, H / 2 + sy], [0, 0, 1]]); R = ypr_R(m['yaw'], m['pitch'], m['roll'])
    C = np.array(m['C'], float); return {'R': R, 't': -R @ C, 'K': K, 'C': C, 'size': [W, H]}

def rays(cm, uv):
    uv = np.atleast_2d(np.asarray(uv, float)); d = (cm['R'].T @ (np.linalg.inv(cm['K']) @ np.c_[uv, np.ones(len(uv))].T)).T
    return d / np.linalg.norm(d, axis=1)[:, None]

def blender_params(m, sensor=36.0):
    """Blender camera: sensor fit horizontal, lens mm, shift in units of the frame width, world matrix columns."""
    W, H = m.get('size', [2752, 1536]); R = ypr_R(m['yaw'], m['pitch'], m['roll'])
    right, down, fwd = R; up = -down
    return {'lens': m['f'] * sensor / W, 'sensor_width': sensor, 'shift_x': -m['shift_px'][0] / W, 'shift_y': m['shift_px'][1] / W,
            'matrix_cols': [right.tolist(), up.tolist(), (-fwd).tolist(), list(m['C'])]}
