// Thin shim on top of the vendored wavelib (2D DWT primitives) implementing
// standard wavelet denoising (2D DWT -> universal/VisuShrink soft-threshold
// on detail sub-bands -> inverse DWT), the well-established denoising recipe
// from Donoho & Johnstone (1994) — this does not reimplement the wavelet
// transform itself, only applies the textbook thresholding step on top of
// wavelib's dwt2/idwt2.
#include "header/wavelib.h"
#include <stdlib.h>
#include <math.h>

static int cmp_double(const void *a, const void *b) {
    double da = *(const double *)a;
    double db = *(const double *)b;
    if (da < db) return -1;
    if (da > db) return 1;
    return 0;
}

static double median_abs(const double *data, int n) {
    if (n <= 0) return 0.0;
    double *tmp = (double *)malloc((size_t)n * sizeof(double));
    if (!tmp) return 0.0;
    for (int i = 0; i < n; i++) tmp[i] = fabs(data[i]);
    qsort(tmp, (size_t)n, sizeof(double), cmp_double);
    double m = (n % 2 == 0) ? (tmp[n / 2 - 1] + tmp[n / 2]) / 2.0 : tmp[n / 2];
    free(tmp);
    return m;
}

static void soft_threshold(double *band, int n, double thresh) {
    for (int i = 0; i < n; i++) {
        double v = band[i];
        double av = fabs(v);
        band[i] = (av > thresh) ? (v > 0 ? av - thresh : -(av - thresh)) : 0.0;
    }
}

// Denoises one single-channel image (row-major, `rows`*`cols` doubles,
// modified in place) using a `levels`-level 2D DWT with the given wavelet
// (e.g. "db4", "haar", "sym8" — any name wavelib's wave_init recognizes).
// Returns 0 on success, non-zero on failure (invalid dimensions/levels).
int reclaim_wavelet_denoise_channel(double *data, int rows, int cols, int levels, const char *wavelet_name) {
    if (!data || rows <= 0 || cols <= 0 || levels <= 0) return 1;

    wave_object wave = wave_init(wavelet_name);
    if (!wave) return 2;

    wt2_object wt = wt2_init(wave, "dwt", rows, cols, levels);
    if (!wt) { wave_free(wave); return 3; }

    double *coeffs = dwt2(wt, data);
    if (!coeffs) { wt2_free(wt); wave_free(wave); return 4; }

    // Estimate noise sigma from the finest-level diagonal detail band (MAD
    // estimator, the standard choice for VisuShrink) and derive the
    // universal threshold sigma * sqrt(2 * ln(N)).
    int drows, dcols;
    double *d1 = getWT2Coeffs(wt, coeffs, 1, "D", &drows, &dcols);
    double sigma = median_abs(d1, drows * dcols) / 0.6745;
    double universal_thresh = sigma * sqrt(2.0 * log((double)(rows * cols)));

    const char *band_types[3] = { "H", "V", "D" };
    for (int level = 1; level <= levels; level++) {
        for (int b = 0; b < 3; b++) {
            int br, bc;
            double *band = getWT2Coeffs(wt, coeffs, level, band_types[b], &br, &bc);
            soft_threshold(band, br * bc, universal_thresh);
        }
    }

    idwt2(wt, coeffs, data);

    free(coeffs);
    wt2_free(wt);
    wave_free(wave);
    return 0;
}
