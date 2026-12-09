package windows

// The shadow of the host of a layer (docs/spec/native-surfaces.md#surface-host-container): the shadow of the frame of a layer of canvas
// 9 of Main.dc.html, 0 14px 40px rgba(20, 24, 40, 0.28), which the shadow host of a host of layer 20 draws. It is pure arithmetic, so it
// builds and is tested on every platform, and the Rust host computes the same pixels (docs/spec/cases/layer-shadow.json).

import "math"

const (
	// The radius of the corners of the host of a layer, and the reach of its shadow around the host, in device-independent pixels: the
	// blur of 40 moved down by the offset of 14.
	layerCorner   = 10.0
	shadowSide    = 40.0
	shadowTop     = 26.0
	shadowBottom  = 54.0
	shadowOffset  = 14.0
	shadowBlur    = 40.0
	shadowOpacity = 0.28
)

// shadowErfc is the complementary error function by the rational approximation 7.1.26 of Abramowitz and Stegun, whose error stays
// below 1.5e-7, far below one step of an 8-bit alpha. The Rust host uses the same approximation, so both draw the same bytes.
func shadowErfc(x float64) float64 {
	z := math.Abs(x)
	t := 1 / (1 + 0.3275911*z)
	poly := t * (0.254829592 + t*(-0.284496736+t*(1.421413741+t*(-1.453152027+t*1.061405429))))
	tail := poly * math.Exp(-z*z)
	if x >= 0 {
		return tail
	}
	return 2 - tail
}

// shadowPixels returns the premultiplied B, G, R, A pixels of a shadow of width × height pixels at scale, top row first: the shadow of
// the rounded rectangle that lies inside it at the reach of the shadow, moved down by the offset, blurred as CSS blurs a shadow, by a
// Gaussian of half the blur as its deviation.
func shadowPixels(width, height int32, scale float64) []uint32 {
	pixels := make([]uint32, int(width)*int(height))
	left, top := shadowSide*scale, (shadowTop+shadowOffset)*scale
	right, bottom := float64(width)-shadowSide*scale, float64(height)-(shadowBottom-shadowOffset)*scale
	radius, deviation := layerCorner*scale, shadowBlur/2*scale
	for y := range height {
		for x := range width {
			// The signed distance of the centre of the pixel to the rounded rectangle, negative inside it.
			px, py := float64(x)+0.5, float64(y)+0.5
			across := math.Max(left+radius-px, px-(right-radius))
			down := math.Max(top+radius-py, py-(bottom-radius))
			distance := math.Hypot(math.Max(across, 0), math.Max(down, 0)) + math.Min(math.Max(across, down), 0) - radius
			coverage := 0.5 * shadowErfc(distance/(deviation*math.Sqrt2))
			alpha := uint32(math.Round(shadowOpacity * coverage * 255))
			channel := func(value uint32) uint32 { return (value*alpha + 127) / 255 }
			pixels[int(y)*int(width)+int(x)] = alpha<<24 | channel(20)<<16 | channel(24)<<8 | channel(40)
		}
	}
	return pixels
}
