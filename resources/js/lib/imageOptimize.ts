function loadImageFromFile(file: File): Promise<{ img: HTMLImageElement; revoke: () => void }> {
    return new Promise((resolve, reject) => {
        const url = URL.createObjectURL(file);
        const img = new Image();
        img.onload = () => resolve({ img, revoke: () => URL.revokeObjectURL(url) });
        img.onerror = () => {
            URL.revokeObjectURL(url);
            reject(new Error('Gagal memuat gambar'));
        };
        img.src = url;
    });
}

function canvasToBlob(canvas: HTMLCanvasElement, type: string, quality: number): Promise<Blob | null> {
    return new Promise((resolve) => {
        canvas.toBlob((blob) => resolve(blob), type, quality);
    });
}

/**
 * Resizes large posters client-side (max 1600px) and converts to WebP when smaller than the source file.
 */
export async function optimizePosterFile(file: File): Promise<{ file: File; savedBytes: number }> {
    if (typeof window === 'undefined' || !file.type.startsWith('image/')) {
        return { file, savedBytes: 0 };
    }

    try {
        const { img, revoke } = await loadImageFromFile(file);
        try {
            const maxDim = 1600;
            const scale = Math.min(1, maxDim / Math.max(img.naturalWidth || 1, img.naturalHeight || 1));
            const width = Math.max(1, Math.round(img.naturalWidth * scale));
            const height = Math.max(1, Math.round(img.naturalHeight * scale));

            if (scale === 1 && file.type === 'image/webp' && file.size <= 350 * 1024) {
                return { file, savedBytes: 0 };
            }

            const canvas = document.createElement('canvas');
            canvas.width = width;
            canvas.height = height;
            const ctx = canvas.getContext('2d');
            if (!ctx) return { file, savedBytes: 0 };
            ctx.drawImage(img, 0, 0, width, height);

            const blob = await canvasToBlob(canvas, 'image/webp', 0.85);
            if (!blob || blob.size === 0 || blob.size >= file.size) {
                return { file, savedBytes: 0 };
            }

            const baseName = file.name.replace(/\.[^.]+$/, '') || 'poster';
            const optimized = new File([blob], `${baseName}.webp`, { type: 'image/webp' });
            return {
                file: optimized,
                savedBytes: Math.max(0, file.size - optimized.size),
            };
        } finally {
            revoke();
        }
    } catch {
        return { file, savedBytes: 0 };
    }
}

/**
 * Cover-crops and encodes an uploaded image into a 1684x1190 A4-landscape JPEG ready for PDF embedding.
 */
export async function optimizeCertificateBgFile(file: File): Promise<File> {
    if (typeof window === 'undefined' || !file.type.startsWith('image/')) {
        return file;
    }

    try {
        const { img, revoke } = await loadImageFromFile(file);
        try {
            const targetW = 1684;
            const targetH = 1190;
            const canvas = document.createElement('canvas');
            canvas.width = targetW;
            canvas.height = targetH;
            const ctx = canvas.getContext('2d');
            if (!ctx) return file;

            ctx.fillStyle = '#ffffff';
            ctx.fillRect(0, 0, targetW, targetH);

            const srcW = img.naturalWidth || targetW;
            const srcH = img.naturalHeight || targetH;
            const scale = Math.max(targetW / srcW, targetH / srcH);
            const drawW = srcW * scale;
            const drawH = srcH * scale;
            const dx = (targetW - drawW) / 2;
            const dy = (targetH - drawH) / 2;
            ctx.drawImage(img, dx, dy, drawW, drawH);

            const blob = await canvasToBlob(canvas, 'image/jpeg', 0.88);
            if (!blob || blob.size === 0) return file;

            const baseName = file.name.replace(/\.[^.]+$/, '') || 'certificate-bg';
            return new File([blob], `${baseName}.jpg`, { type: 'image/jpeg' });
        } finally {
            revoke();
        }
    } catch {
        return file;
    }
}
