"""Convert MediaPipe's selfie_segmenter_landscape.tflite to the small format read by
crates/frostcap-render/src/segment.rs, and draw the test fixtures.

Developer tool, never shipped. Needs `pip install numpy pillow tflite ai-edge-litert`.

    python -I convert-selfie-model.py MODEL.tflite MODEL_DIR FIXTURE_DIR

Format (little-endian): b"FCSG", u32 op count, then per op
    u8 kind, u8 stride, u8 valid_padding, u8 kernel, u16 input_a, u16 input_b,
    u16 out_h, u16 out_w, u16 out_c, u16 weight_count_hi, u16 weight_count_lo,
    f16 weights..., f16 bias... (bias only for the three convolution kinds).
Value 0 is the input picture; op i writes value i + 1.
"""
import struct
import sys
from pathlib import Path

import numpy as np
import tflite
from ai_edge_litert.interpreter import Interpreter
from PIL import Image, ImageDraw

KINDS = {
    "CONV_2D": 0, "DEPTHWISE_CONV_2D": 1, "Convolution2DTransposeBias": 2, "RELU": 3,
    "HARD_SWISH": 4, "LOGISTIC": 5, "MEAN": 6, "MUL": 7, "ADD": 8, "RESIZE_BILINEAR": 9,
}


def convert(path):
    model = tflite.Model.GetRootAsModel(path.read_bytes(), 0)
    graph = model.Subgraphs(0)
    names = {v: k for k, v in vars(tflite.BuiltinOperator).items() if not k.startswith("_")}

    def constant(index):
        t = graph.Tensors(index)
        dtype = {tflite.TensorType.FLOAT16: "<f2", tflite.TensorType.FLOAT32: "<f4"}[t.Type()]
        data = model.Buffers(t.Buffer()).DataAsNumpy()
        return np.frombuffer(data.tobytes(), dtype).reshape(t.ShapeAsNumpy())

    constants = {}  # tensor index -> array, for DEQUANTIZE outputs
    values = {graph.Inputs(0): 0}  # tensor index -> value number
    ops = []
    for i in range(graph.OperatorsLength()):
        op = graph.Operators(i)
        code = model.OperatorCodes(op.OpcodeIndex())
        name = names[max(code.BuiltinCode(), code.DeprecatedBuiltinCode())]
        if name == "CUSTOM":
            name = code.CustomCode().decode()
        if name == "DEQUANTIZE":
            constants[op.Outputs(0)] = constant(op.Inputs(0))
            continue
        inputs = [op.Inputs(n) for n in range(op.InputsLength())]
        out = op.Outputs(0)
        _, h, w, c = graph.Tensors(out).ShapeAsNumpy()
        stride, valid, kernel, weights = 1, 0, 0, []
        second = 0
        if name in ("CONV_2D", "DEPTHWISE_CONV_2D"):
            options = (tflite.Conv2DOptions if name == "CONV_2D" else tflite.DepthwiseConv2DOptions)()
            table = op.BuiltinOptions()
            options.Init(table.Bytes, table.Pos)
            assert options.FusedActivationFunction() == 0 and options.StrideW() == options.StrideH()
            assert options.DilationWFactor() == 1 and options.DilationHFactor() == 1
            stride, valid = options.StrideW(), options.Padding()
            w_array = constants[inputs[1]]
            assert w_array.shape[1] == w_array.shape[2]
            kernel = w_array.shape[1]
            weights = [w_array, constants[inputs[2]]]
        elif name == "Convolution2DTransposeBias":
            stride, kernel = 2, 2
            assert constants[inputs[1]].shape[:3] == (1, 2, 2)
            weights = [constants[inputs[1]], constants[inputs[2]]]
        elif name in ("MUL", "ADD"):
            second = values[inputs[1]]
        values[out] = len(ops) + 1
        ops.append((KINDS[name], stride, valid, kernel, values[inputs[0]], second, h, w, c, weights))

    blob = bytearray(b"FCSG" + struct.pack("<I", len(ops)))
    for kind, stride, valid, kernel, a, b, h, w, c, weights in ops:
        flat = np.concatenate([x.ravel() for x in weights]) if weights else np.zeros(0)
        blob += struct.pack("<BBBBHHHHHHH", kind, stride, valid, kernel, a, b, h, w, c, flat.size >> 16, flat.size & 0xFFFF)
        blob += flat.astype("<f2").tobytes()
    return bytes(blob)


def drawn_figure():
    """A flat cartoon head and shoulders: a made-up picture, safe to commit."""
    image = Image.new("RGB", (256, 144), (170, 185, 200))
    d = ImageDraw.Draw(image)
    d.rectangle((10, 10, 70, 90), fill=(120, 95, 70))
    d.ellipse((66, 92, 190, 220), fill=(40, 70, 120))
    d.rectangle((114, 70, 142, 100), fill=(196, 140, 110))
    d.ellipse((98, 18, 158, 92), fill=(214, 160, 128))
    d.chord((96, 12, 160, 66), 180, 360, fill=(70, 45, 30))
    for x in (112, 138):
        d.ellipse((x, 48, x + 8, 54), fill=(40, 30, 30))
    d.line((116, 74, 140, 74), fill=(150, 80, 70), width=3)
    return np.asarray(image, np.uint8)


def fixtures(path, out):
    net = Interpreter(model_path=str(path))
    net.allocate_tensors()
    picture = drawn_figure()
    net.set_tensor(net.get_input_details()[0]["index"], picture[None].astype(np.float32) / 255)
    net.invoke()
    mask = net.get_tensor(net.get_output_details()[0]["index"])[0, :, :, 0]
    share = float((mask > 0.5).mean())
    assert 0.05 < share < 0.8, f"fixture finds {share:.0%} person; it must show both"
    (out / "selfie_input.rgb").write_bytes(picture.tobytes())
    (out / "selfie_mask.u8").write_bytes(np.round(mask * 255).astype(np.uint8).tobytes())
    print(f"person share {share:.1%}")


def main():
    model, model_dir, fixture_dir = (Path(a) for a in sys.argv[1:4])
    model_dir.mkdir(parents=True, exist_ok=True)
    fixture_dir.mkdir(parents=True, exist_ok=True)
    blob = convert(model)
    (model_dir / "selfie_landscape.fcseg").write_bytes(blob)
    print(f"model {len(blob)} bytes")
    fixtures(model, fixture_dir)


if __name__ == "__main__":
    main()
