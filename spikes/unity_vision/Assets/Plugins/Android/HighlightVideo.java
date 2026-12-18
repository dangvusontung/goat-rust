package com.goatlab.video;

import android.app.Activity;
import android.content.ContentResolver;
import android.content.ContentValues;
import android.graphics.ImageFormat;
import android.media.Image;
import android.media.MediaCodec;
import android.media.MediaCodecInfo;
import android.media.MediaFormat;
import android.media.MediaMuxer;
import android.net.Uri;
import android.os.Build;
import android.os.Environment;
import android.provider.MediaStore;
import java.io.File;
import java.io.FileInputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.nio.ByteBuffer;
import java.util.UUID;

public final class HighlightVideo {
    private final MediaCodec.BufferInfo info = new MediaCodec.BufferInfo();
    private final Activity activity;
    private final int width, height;
    private final File temp;
    private MediaCodec encoder;
    private MediaMuxer muxer;
    private int track = -1, frames, written;

    public HighlightVideo(Activity activity, int width, int height) throws IOException {
        this.activity = activity;
        this.width = width;
        this.height = height;
        temp = File.createTempFile("highlight", ".mp4", activity.getCacheDir());
        try {
            MediaFormat format = MediaFormat.createVideoFormat("video/avc", width, height);
            format.setInteger(MediaFormat.KEY_COLOR_FORMAT, MediaCodecInfo.CodecCapabilities.COLOR_FormatYUV420Flexible);
            format.setInteger(MediaFormat.KEY_BIT_RATE, 6000000);
            format.setInteger(MediaFormat.KEY_FRAME_RATE, 30);
            format.setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, 1);
            encoder = MediaCodec.createEncoderByType("video/avc");
            encoder.configure(format, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE);
            encoder.start();
            muxer = new MediaMuxer(temp.getPath(), MediaMuxer.OutputFormat.MUXER_OUTPUT_MPEG_4);
        } catch (IOException | RuntimeException error) {
            close();
            throw error;
        }
    }

    private int input() throws IOException {
        for (int i = 0; i < 100; i++) {
            drain(false);
            int index = encoder.dequeueInputBuffer(10000);
            if (index >= 0) return index;
        }
        throw new IOException("Video input timeout");
    }

    public void frame(byte[] rgba) throws IOException {
        int index = input();
        Image image = encoder.getInputImage(index);
        if (image == null || image.getFormat() != ImageFormat.YUV_420_888)
            throw new IOException("No flexible YUV input");
        Image.Plane[] planes = image.getPlanes();
        ByteBuffer y = planes[0].getBuffer(), u = planes[1].getBuffer(), v = planes[2].getBuffer();
        int stride = planes[1].getPixelStride();
        for (int row = 0; row < height; row++) {
            // ReadPixels starts at the bottom left.
            int src = (height - 1 - row) * width * 4;
            int luma = row * planes[0].getRowStride();
            int chroma = (row / 2) * planes[1].getRowStride();
            for (int x = 0; x < width; x++, src += 4) {
                int r = rgba[src] & 255, g = rgba[src+1] & 255, b = rgba[src+2] & 255;
                y.put(luma+x, (byte)(16 + ((66*r + 129*g + 25*b + 128) >> 8)));
                if (((row | x) & 1) == 0) {
                    int offset = chroma + (x / 2) * stride;
                    u.put(offset, (byte)(128 + ((-38*r - 74*g + 112*b + 128) >> 8)));
                    v.put(offset, (byte)(128 + ((112*r - 94*g - 18*b + 128) >> 8)));
                }
            }
        }
        encoder.queueInputBuffer(index, 0, width * height * 3 / 2, frames++ * 1000000L / 30, 0);
    }

    private void drain(boolean finishing) throws IOException {
        int retries = 0;
        while (true) {
            int index = encoder.dequeueOutputBuffer(info, finishing ? 10000 : 0);
            if (index == MediaCodec.INFO_TRY_AGAIN_LATER) {
                if (!finishing) return;
                if (++retries > 200) throw new IOException("Video output timeout");
            } else if (index == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED) {
                track = muxer.addTrack(encoder.getOutputFormat());
                muxer.start();
            } else if (index >= 0) {
                if (info.size > 0 && (info.flags & MediaCodec.BUFFER_FLAG_CODEC_CONFIG) == 0) {
                    muxer.writeSampleData(track, encoder.getOutputBuffer(index), info);
                    written++;
                }
                encoder.releaseOutputBuffer(index, false);
                if ((info.flags & MediaCodec.BUFFER_FLAG_END_OF_STREAM) != 0) return;
            }
        }
    }

    public void finish() throws IOException {
        encoder.queueInputBuffer(input(), 0, 0, frames * 1000000L / 30, MediaCodec.BUFFER_FLAG_END_OF_STREAM);
        drain(true);
        if (written == 0) throw new IOException("Empty highlight");
        muxer.stop();
        muxer.release();
        muxer = null;
        String name = "GOAT-" + UUID.randomUUID() + ".mp4";
        if (Build.VERSION.SDK_INT < 29) {
            File dir = activity.getExternalFilesDir(Environment.DIRECTORY_MOVIES);
            if (dir == null) throw new IOException("Movies unavailable");
            File dest = new File(dir, name);
            try (OutputStream out = new java.io.FileOutputStream(dest)) {
                copy(out);
            } catch (IOException error) {
                dest.delete();
                throw error;
            }
            return;
        }
        ContentResolver resolver = activity.getContentResolver();
        ContentValues values = new ContentValues();
        values.put(MediaStore.Video.Media.DISPLAY_NAME, name);
        values.put(MediaStore.Video.Media.MIME_TYPE, "video/mp4");
        values.put(MediaStore.Video.Media.RELATIVE_PATH, "Movies/GOAT");
        values.put(MediaStore.Video.Media.IS_PENDING, 1);
        Uri uri = resolver.insert(MediaStore.Video.Media.EXTERNAL_CONTENT_URI, values);
        if (uri == null) throw new IOException("Cannot create video");
        try {
            try (OutputStream out = resolver.openOutputStream(uri)) {
                if (out == null) throw new IOException("Cannot open video");
                copy(out);
            }
            values.clear();
            values.put(MediaStore.Video.Media.IS_PENDING, 0);
            if (resolver.update(uri, values, null, null) != 1) throw new IOException("Cannot publish video");
        } catch (IOException | RuntimeException error) {
            resolver.delete(uri, null, null);
            throw error;
        }
    }

    private void copy(OutputStream out) throws IOException {
        try (FileInputStream in = new FileInputStream(temp)) {
            byte[] block = new byte[65536];
            int count;
            while ((count = in.read(block)) != -1) out.write(block, 0, count);
        }
    }

    public void close() {
        try {
            if (encoder != null) encoder.release();
        } finally {
            try {
                if (muxer != null) muxer.release();
            } finally {
                temp.delete();
            }
        }
    }
}
