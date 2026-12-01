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
