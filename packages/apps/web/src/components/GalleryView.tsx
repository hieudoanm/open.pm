'use client';

import { useEffect, useState } from 'react';
import { PiDownload, PiFile, PiImageSquare } from 'react-icons/pi';

import { API_URL, api } from '@/lib/api';
import type { Project } from '@/lib/types';

interface GalleryAttachment {
  id: string;
  task_id: string;
  filename: string;
  content_type: string;
  size_bytes: number;
  created_at: string;
  task_title: string;
  project_id: string;
}

function formatSize(bytes: number) {
  if (bytes > 1024 * 1024) {
    return `${(bytes / 1024 / 1024).toFixed(1)} MiB`;
  }
  if (bytes > 1024) {
    return `${(bytes / 1024).toFixed(0)} KiB`;
  }
  return `${bytes} B`;
}

export default function GalleryView({ projects }: { projects: Project[] }) {
  const [attachments, setAttachments] = useState<GalleryAttachment[]>([]);
  const [loading, setLoading] = useState(true);
  const [projectId, setProjectId] = useState('all');

  useEffect(() => {
    let cancelled = false;
    api<GalleryAttachment[]>('/api/gallery')
      .then((items) => {
        if (!cancelled) {
          setAttachments(items);
          setLoading(false);
        }
      })
      .catch(() => {
        if (!cancelled) {
          setAttachments([]);
          setLoading(false);
        }
      });
    return () => {
      cancelled = true;
    };
  }, []);

  const filtered =
    projectId === 'all'
      ? attachments
      : attachments.filter((item) => item.project_id === projectId);
  const images = filtered.filter((item) =>
    item.content_type.startsWith('image/')
  );
  const files = filtered.filter(
    (item) => !item.content_type.startsWith('image/')
  );

  return (
    <section className="space-y-4" data-testid="gallery-view">
      <div className="flex items-center gap-2">
        <h2 className="text-lg font-semibold">Attachments</h2>
        <select
          className="select select-bordered select-sm ml-auto"
          value={projectId}
          onChange={(event) => setProjectId(event.target.value)}
        >
          <option value="all">All projects</option>
          {projects.map((project) => (
            <option key={project.id} value={project.id}>
              {project.name}
            </option>
          ))}
        </select>
      </div>
      {loading && <span className="loading loading-spinner" />}
      {!loading && filtered.length === 0 && (
        <p className="text-sm opacity-60">
          No attachments yet. Upload files from any task drawer.
        </p>
      )}
      {images.length > 0 && (
        <div className="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-4">
          {images.map((item) => (
            <a
              key={item.id}
              className="card card-bordered group bg-base-100 shadow-sm"
              href={`${API_URL}/api/attachments/${item.id}/download`}
              download={item.filename}
            >
              <figure className="aspect-video overflow-hidden bg-base-200">
                {/* eslint-disable-next-line @next/next/no-img-element */}
                <img
                  src={`${API_URL}/api/attachments/${item.id}/download`}
                  alt={item.filename}
                  className="h-full w-full object-cover transition group-hover:scale-105"
                  loading="lazy"
                />
              </figure>
              <div className="card-body gap-0 p-3">
                <p className="truncate text-sm font-medium">{item.filename}</p>
                <p className="truncate text-xs opacity-60">
                  {item.task_title} · {formatSize(item.size_bytes)}
                </p>
              </div>
            </a>
          ))}
        </div>
      )}
      {files.length > 0 && (
        <ul className="space-y-1">
          {files.map((item) => (
            <li
              key={item.id}
              className="flex items-center gap-3 rounded-box border border-base-300 bg-base-100 px-3 py-2"
            >
              {item.content_type.startsWith('image/') ? (
                <PiImageSquare className="text-lg opacity-60" />
              ) : (
                <PiFile className="text-lg opacity-60" />
              )}
              <div className="min-w-0 grow">
                <p className="truncate text-sm font-medium">{item.filename}</p>
                <p className="truncate text-xs opacity-60">
                  {item.task_title} · {formatSize(item.size_bytes)} ·{' '}
                  {new Date(item.created_at).toLocaleDateString()}
                </p>
              </div>
              <a
                className="btn btn-ghost btn-sm btn-square"
                href={`${API_URL}/api/attachments/${item.id}/download`}
                download={item.filename}
                aria-label={`Download ${item.filename}`}
              >
                <PiDownload />
              </a>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
