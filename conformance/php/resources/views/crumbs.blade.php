@if ($breadcrumbs->isEmpty())
    <p>No breadcrumbs</p>
@else
    <ul class="crumbs">
        @foreach ($breadcrumbs as $crumb)
            <li>{{ $loop->index }}:{{ $crumb->title }}@if (!empty($crumb->url)) ({{ $crumb->url }})@endif</li>
        @endforeach
    </ul>
@endif
